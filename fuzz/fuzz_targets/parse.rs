#![no_main]

use libfuzzer_sys::fuzz_target;
use std::borrow::Cow;
use std::str::FromStr;
use web_url::ParseError::{
    InvalidFragment, InvalidHost, InvalidPath, InvalidPort, InvalidQuery, InvalidScheme,
    InvalidUserInfo, InvalidUtf8, UserInfoNotSupported,
};
use web_url::address::{Domain, HostRef, IPAddress, IPv4Address, IPv6Address};
use web_url::{InvalidUrlError, ParseError, UserInfo, WebUrl};

/// The parts of a normalized URL, in URL order.
///
/// The scheme has the `://` that follows it & each other part has the char that starts it.
type Parts = [String; 6];

/// The username & the optional password of the user info.
type UserInfoParts = (String, Option<String>);

fuzz_target!(|data: &[u8]| {
    // A byte that is not ASCII is invalid in every part.
    // So the U+FFFD of an invalid UTF-8 sequence gets the same error.
    let text: Cow<str> = String::from_utf8_lossy(data);
    let expected: Result<Parts, ParseError> = normalize(&text);
    let url: Result<WebUrl, ParseError> = WebUrl::parse(data);
    assert_eq!(url.as_ref().map(parts_of).map_err(|error| *error), expected);
    assert_eq!(WebUrl::from_str(&text), url);
    assert_eq!(WebUrl::try_from(text.as_ref()), url);
    check_string(&text, &url);
    check_user_info(data, &text);

    if let Ok(url) = url {
        check_url(&url);
    }
});

/// Splits the `text` before the first of the `chars`, which starts the second part.
fn split_before<'a>(text: &'a str, chars: &str) -> (&'a str, &'a str) {
    text.split_at(text.find(|c| chars.contains(c)).unwrap_or(text.len()))
}

/// Normalizes the `url` by the documented rules, one part at a time in URL order.
///
/// The error is the one of the first part that is not valid.
fn normalize(url: &str) -> Result<Parts, ParseError> {
    let (scheme, rest) = url.split_once("://").ok_or(InvalidScheme)?;
    let (authority, rest) = split_before(rest, "/?#");
    let (path, rest) = split_before(rest, "?#");
    let (query, fragment) = split_before(rest, "#");

    let scheme: String = normalize_scheme(scheme)?;
    let (host, port) = split_authority(authority)?;
    Ok([
        scheme,
        normalize_host(host)?,
        normalize_port(port)?,
        normalize_path(path)?,
        normalize_prefixed(query).ok_or(InvalidQuery)?,
        normalize_prefixed(fragment).ok_or(InvalidFragment)?,
    ])
}

/// Normalizes the `url` with its user info split off by the documented rules.
///
/// - The user info runs to the last '@' char of the authority, so an '@' char in it is invalid.
/// - The user info is checked after the scheme & before the other parts.
/// - The username ends at the first ':' char of the user info.
fn normalize_with_user_info(url: &str) -> Result<(Parts, Option<UserInfoParts>), ParseError> {
    let Some((scheme, rest)) = url.split_once("://") else {
        return normalize(url).map(|parts| (parts, None));
    };
    let (authority, after) = split_before(rest, "/?#");
    let Some((user_info, host)) = authority.rsplit_once('@') else {
        return normalize(url).map(|parts| (parts, None));
    };

    normalize_scheme(scheme)?;
    if user_info.contains('@') || normalize_octets(user_info, false).is_none() {
        return Err(InvalidUserInfo);
    }
    let parts: Parts = normalize(&format!("{}://{}{}", scheme, host, after))?;
    let (username, password) = match user_info.split_once(':') {
        Some((username, password)) => (username, Some(String::from(password))),
        None => (user_info, None),
    };
    Ok((parts, Some((String::from(username), password))))
}

/// Normalizes the `scheme`, which is a letter & then letters, digits, & `+-.` chars.
fn normalize_scheme(scheme: &str) -> Result<String, ParseError> {
    let valid: bool = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    if valid {
        Ok(scheme.to_ascii_lowercase() + "://")
    } else {
        Err(InvalidScheme)
    }
}

/// Splits the `authority` into the host & the port, which is empty or starts with its ':' char.
///
/// - An authority with an '@' char has user info, which is rejected in every form of it.
/// - A bracketed address ends at its first ']' char, if the port or the end follows that char.
/// - Otherwise the port follows the last ':' char.
fn split_authority(authority: &str) -> Result<(&str, &str), ParseError> {
    if authority.contains('@') {
        return Err(UserInfoNotSupported);
    }
    if authority.starts_with('[')
        && let Some(close) = authority.find(']')
        && (authority[close + 1..].is_empty() || authority[close + 1..].starts_with(':'))
    {
        return Ok(authority.split_at(close + 1));
    }
    Ok(authority.split_at(authority.rfind(':').unwrap_or(authority.len())))
}

/// Normalizes the `host`, which is a bracketed IPv6 address, an IPv4 address, or a domain name.
///
/// The `address` crate decides which hosts are valid & has the canonical form of each.
fn normalize_host(host: &str) -> Result<String, ParseError> {
    let text: &[u8] = host.as_bytes();
    let host: Option<String> = if let Some(ip) = host.strip_prefix('[') {
        let ip: Option<&str> = ip.strip_suffix(']');
        let ip: Option<IPv6Address> = ip.and_then(|ip| IPv6Address::parse(ip.as_bytes()).ok());
        ip.map(|ip| format!("[{}]", ip))
    } else if let Ok(ip) = IPv4Address::parse(text) {
        Some(ip.to_string())
    } else {
        let domain: Option<Domain> = Domain::parse(text).ok();
        domain.map(|domain| String::from(domain.name()))
    };
    host.ok_or(InvalidHost)
}

/// Normalizes the `port`, which is empty or a ':' char & then the digits of a [u16].
///
/// - A port with no digits is dropped along with its ':' char.
/// - The leading zeros of a port are dropped.
fn normalize_port(port: &str) -> Result<String, ParseError> {
    let digits: &str = port.strip_prefix(':').unwrap_or(port);
    if digits.is_empty() {
        return Ok(String::default());
    }

    // The digits are checked first, since a [u16] is also parsed from a '+' char & digits.
    let valid: bool = digits.bytes().all(|c| c.is_ascii_digit());
    let digits: &str = digits.trim_start_matches('0');
    let port: Option<u16> = if digits.is_empty() {
        Some(0)
    } else {
        digits.parse().ok()
    };
    let port: Option<u16> = port.filter(|_| valid);
    port.map(|port| format!(":{}", port)).ok_or(InvalidPort)
}

/// Normalizes the `path`, which is empty or starts with a '/' char.
///
/// - An empty path is the '/' path.
/// - The octets of the unreserved chars are decoded & then the dot-segments are removed.
fn normalize_path(path: &str) -> Result<String, ParseError> {
    if path.is_empty() {
        return Ok(String::from("/"));
    }

    let path: String = normalize_octets(path, true).ok_or(InvalidPath)?;
    Ok(remove_dot_segments(path.as_str()))
}

/// Normalizes the `text`, which is empty or a query or fragment with the char that starts it.
///
/// The text is `None` if it is not valid.
fn normalize_prefixed(text: &str) -> Option<String> {
    let mut chars: std::str::Chars = text.chars();
    let Some(prefix) = chars.next() else {
        return Some(String::default());
    };
    let rest: String = normalize_octets(chars.as_str(), false)?;
    Some(format!("{}{}", prefix, rest))
}

/// Normalizes the percent-encoded octets of the `text`, which is `None` if it is not valid.
///
/// - The valid chars are the letters, the digits, & the `-._~!$&'()*+,;=:@/?` chars.
/// - A '%' char starts an octet, which is the '%' char & then two hex digits.
/// - The octet of an unreserved char is decoded if `decode` is set.
fn normalize_octets(text: &str, decode: bool) -> Option<String> {
    let mut normalized: String = String::default();
    let mut rest: &[u8] = text.as_bytes();
    while let Some((c, after)) = rest.split_first() {
        rest = after;
        if *c == b'%' {
            let (hex, after) = rest.split_at_checked(2)?;
            rest = after;
            normalized.push_str(normalize_octet(hex, decode)?.as_str());
        } else if c.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/?".contains(c) {
            normalized.push(char::from(*c));
        } else {
            return None;
        }
    }
    Some(normalized)
}

/// Normalizes the octet with the `hex` digits, which is `None` if they are not hex digits.
///
/// - The octet of an unreserved char is the char itself if `decode` is set.
/// - Any other octet has its hex digits made uppercase.
fn normalize_octet(hex: &[u8], decode: bool) -> Option<String> {
    let hex: &str = std::str::from_utf8(hex).ok()?;
    if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }

    let c: char = char::from(u8::from_str_radix(hex, 16).ok()?);
    if decode && (c.is_ascii_alphanumeric() || "-._~".contains(c)) {
        Some(String::from(c))
    } else {
        Some(format!("%{}", hex.to_ascii_uppercase()))
    }
}

/// Removes the dot-segments of the `path` with the algorithm of the RFC, step by step.
///
/// The steps for a relative path are left out, since the `path` starts with a '/' char.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-5.2.4>
fn remove_dot_segments(path: &str) -> String {
    let mut input: &str = path;
    let mut output: String = String::default();
    while !input.is_empty() {
        if input.starts_with("/./") {
            input = &input[2..];
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") {
            input = &input[3..];
            output.truncate(output.rfind('/').unwrap_or(0));
        } else if input == "/.." {
            input = "/";
            output.truncate(output.rfind('/').unwrap_or(0));
        } else {
            let end: usize = input[1..].find('/').map_or(input.len(), |index| index + 1);
            output.push_str(&input[..end]);
            input = &input[end..];
        }
    }
    output
}

/// Gets the parts of the `url` from its properties, in URL order.
fn parts_of(url: &WebUrl) -> Parts {
    [
        format!("{}://", url.scheme()),
        String::from(url.host_str()),
        url.port()
            .map_or(String::default(), |port| format!(":{}", port)),
        String::from(url.path().as_str()),
        String::from(url.query().map_or("", |query| query.as_str())),
        String::from(url.fragment().map_or("", |fragment| fragment.as_str())),
    ]
}

/// Checks that parsing the `text` as a [String] agrees with the parsed `url`.
///
/// The error must return the unmodified `text`.
fn check_string(text: &str, url: &Result<WebUrl, ParseError>) {
    let result: Result<WebUrl, InvalidUrlError> = WebUrl::try_from(String::from(text));
    let result: Result<WebUrl, (ParseError, String)> =
        result.map_err(|error| (error.error(), error.into_url()));
    let expected: Result<WebUrl, (ParseError, String)> =
        url.clone().map_err(|error| (error, String::from(text)));
    assert_eq!(result, expected);
}

/// Checks that the user info of the `data` is split off by the documented rules.
///
/// The URL that is left is parsed like `parse`, so it never holds user info.
fn check_user_info(data: &[u8], text: &str) {
    let result: Result<(WebUrl, Option<UserInfo>), ParseError> = WebUrl::parse_with_user_info(data);
    let parts: Result<(Parts, Option<UserInfoParts>), ParseError> =
        result.as_ref().map_err(|error| *error).map(|(url, info)| {
            let info: Option<UserInfoParts> = info.map(|info| {
                let password: Option<String> = info.password().map(String::from);
                (String::from(info.username()), password)
            });
            (parts_of(url), info)
        });
    assert_eq!(parts, normalize_with_user_info(text));

    if let Ok((url, Some(info))) = result {
        check_user_info_round_trip(&url, info);
        check_user_info_decoded(info);
        check_user_info_debug(text, info);
    }
}

/// Checks that the user info is written back into the `url` & read back the same.
fn check_user_info_round_trip(url: &WebUrl, info: UserInfo) {
    let text: String = info.to_url_string(url);
    assert_eq!(WebUrl::from_str(&text), Err(UserInfoNotSupported));
    let result: Result<(WebUrl, Option<UserInfo>), ParseError> =
        WebUrl::parse_with_user_info(text.as_bytes());
    assert_eq!(result, Ok((url.clone(), Some(info))));
}

/// Checks that the username & the password of the user info decode like `decode` does.
fn check_user_info_decoded(info: UserInfo) {
    let expected: Result<String, ParseError> = decode(info.username());
    assert_eq!(info.decoded_username().map(Cow::into_owned), expected);

    let expected: Result<Option<String>, ParseError> = info.password().map(decode).transpose();
    let result: Result<Option<String>, ParseError> = info
        .decoded_password()
        .map(|password| password.map(Cow::into_owned));
    assert_eq!(result, expected);
}

/// Decodes the percent-encoded `text`, which is valid user info.
///
/// - A '+' char is not a space, since the user info is not form-encoded.
/// - The decoded bytes must be valid UTF-8.
fn decode(text: &str) -> Result<String, ParseError> {
    let mut bytes: Vec<u8> = Vec::default();
    let mut rest: &str = text;
    while let Some((before, after)) = rest.split_once('%') {
        bytes.extend_from_slice(before.as_bytes());
        bytes.push(u8::from_str_radix(&after[..2], 16).unwrap());
        rest = &after[2..];
    }
    bytes.extend_from_slice(rest.as_bytes());
    String::from_utf8(bytes).map_err(|_| InvalidUtf8)
}

/// Checks that the debug output of the user info & of the error of the `text` never shows it.
///
/// - The user info starts after the first `://` of the `text`.
/// - It ends at the first '@' char, since an '@' char in the user info is invalid.
fn check_user_info_debug(text: &str, info: UserInfo) {
    let password: &str = if info.password().is_some() {
        "Some(<redacted>)"
    } else {
        "None"
    };
    let expected: String = format!(
        "UserInfo {{ username: <redacted>, password: {} }}",
        password
    );
    assert_eq!(format!("{:?}", info), expected);

    let (before, after) = text.split_once('@').unwrap();
    let start: usize = before.find("://").unwrap() + "://".len();
    let redacted: String = format!("{}{}", &before[..start], after);
    let error: InvalidUrlError = WebUrl::try_from(String::from(text)).unwrap_err();
    let expected: String = format!(
        "InvalidUrlError {{ error: UserInfoNotSupported, url: {:?} }}",
        redacted
    );
    assert_eq!(format!("{:?}", error), expected);
}

/// Checks the properties of the `url`, which was parsed & so is normalized.
fn check_url(url: &WebUrl) {
    // The parts are all of the URL string, which is also the display of the URL.
    let text: &str = url.as_str();
    assert_eq!(parts_of(url).concat(), text);
    assert_eq!(url.to_string(), text);
    assert_eq!(url.len(), text.len());

    // A normalized URL is parsed without a change.
    assert_eq!(WebUrl::from_str(text).as_ref(), Ok(url));
    assert_eq!(
        WebUrl::try_from(String::from(text)).ok().as_ref(),
        Some(url)
    );

    let host: String = match url.host() {
        HostRef::Domain(domain) => String::from(domain.name()),
        HostRef::IPAddress(IPAddress::V4(ip)) => ip.to_string(),
        HostRef::IPAddress(IPAddress::V6(ip)) => format!("[{}]", ip),
    };
    assert_eq!(host, url.host_str());
}
