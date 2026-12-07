#![no_main]

use libfuzzer_sys::fuzz_target;
use std::borrow::Cow;
use std::str::FromStr;
use web_url::Error::InvalidPathSegment;
use web_url::address::{HostRef, IPAddress};
use web_url::{Error, Fragment, Path, Query, Scheme, UserInfo, WebUrl};

/// The parts of a normalized URL, in URL order.
///
/// The scheme has the `://` that follows it & each other part has the char that starts it.
type Parts = [String; 6];

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        // The URL is the first line & the text of a part is the rest, which may have more lines.
        let (url, text) = text.split_once('\n').unwrap_or((text, ""));
        if let Ok(url) = WebUrl::from_str(url) {
            check_scheme(&url, text);
            check_host(&url, text);
            check_port(&url, text);
            check_default_port(&url);
            check_path(&url, text);
            check_segment(&url, text);
            check_decoded_segment(&url, text);
            check_query(&url, text);
            check_fragment(&url, text);
            check_decoded_user_info(&url, text);
        }
    }
});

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

/// Checks that the `mutated` URL is the `url` parsed with the `text` as the part at the `index`.
///
/// The parser is the oracle, so a mutation must normalize the text of a part as the parser does.
fn check(url: &WebUrl, index: usize, text: &str, mutated: &WebUrl) {
    let mut parts: Parts = parts_of(url);
    parts[index] = String::from(text);
    let expected: Result<WebUrl, Error> = WebUrl::from_str(parts.concat().as_str());
    assert_eq!(expected.as_ref(), Ok(mutated));
}

/// Checks the scheme mutation with the `text` as the scheme.
fn check_scheme(url: &WebUrl, text: &str) {
    if let Ok(scheme) = Scheme::new(text) {
        let mutated: WebUrl = url.clone().with_scheme(scheme);
        check(url, 0, format!("{}://", text).as_str(), &mutated);
        assert_eq!(mutated.scheme(), scheme);
    }
}

/// Checks the host mutation with the `text` as the host.
///
/// The `text` of an IPv6 address has no brackets, which it has in a URL.
fn check_host(url: &WebUrl, text: &str) {
    if let Ok(host) = HostRef::parse(text.as_bytes()) {
        let mutated: WebUrl = url.clone().with_host(host);
        let text: Cow<str> = match host {
            HostRef::IPAddress(IPAddress::V6(_)) => Cow::Owned(format!("[{}]", text)),
            _ => Cow::Borrowed(text),
        };
        check(url, 1, text.as_ref(), &mutated);
        assert_eq!(mutated.host(), host);
    }
}

/// Checks the port mutation with the `text` as the port, which is no port if it is not a [u16].
fn check_port(url: &WebUrl, text: &str) {
    let port: Option<u16> = text.parse().ok();
    let mutated: WebUrl = url.clone().with_port(port);
    let text: String = port.map_or(String::default(), |port| format!(":{}", port));
    check(url, 2, text.as_str(), &mutated);
    assert_eq!(mutated.port(), port);
}

/// Checks that the removal of the default port only removes the default port of the scheme.
fn check_default_port(url: &WebUrl) {
    let default: bool = url.port().is_some() && url.port() == url.scheme().default_port();
    let mut mutated: WebUrl = url.clone();
    assert_eq!(mutated.remove_default_port(), default);
    if default {
        check(url, 2, "", &mutated);
    } else {
        assert_eq!(&mutated, url);
    }
    assert_eq!(mutated.port_or_default(), url.port_or_default());
}

/// Checks the path mutation with the `text` as the path.
fn check_path(url: &WebUrl, text: &str) {
    if let Ok(path) = Path::new(text) {
        let mutated: WebUrl = url.clone().with_path(path);
        check(url, 3, text, &mutated);
    }
}

/// Percent-encodes every byte of the `text` but the unreserved chars.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-2.3>
fn encode(text: &str) -> String {
    let mut encoded: String = String::default();
    for c in text.bytes() {
        if c.is_ascii_alphanumeric() || b"-._~".contains(&c) {
            encoded.push(char::from(c));
        } else {
            encoded.push_str(format!("%{:02X}", c).as_str());
        }
    }
    encoded
}

/// Gets the path of the `url` with the `segment` added.
///
/// The `segment` replaces the empty last segment of a path that ends with a '/' char.
fn path_with(url: &WebUrl, segment: &str) -> String {
    let path: &str = url.path().as_str();
    let slash: &str = if path.ends_with('/') { "" } else { "/" };
    format!("{}{}{}", path, slash, segment)
}

/// Checks the segment mutation with the `text` as the segment.
///
/// - A segment with a char that is not valid in a path segment is an error.
/// - A dot-segment is an error in any spelling, since `%2e` is a '.' char.
/// - The error holds the unchanged URL.
fn check_segment(url: &WebUrl, text: &str) {
    let mutated: Result<WebUrl, (Error, WebUrl)> = url
        .clone()
        .with_segment(text)
        .map_err(|error| (error.error(), error.into_value()));
    let is_valid: bool = !text.contains('/') && Path::is_valid(format!("/{}", text).as_str());
    let dots: String = text.replace("%2e", ".").replace("%2E", ".");
    if !is_valid || matches!(dots.as_str(), "." | "..") {
        assert_eq!(mutated, Err((InvalidPathSegment, url.clone())));
        return;
    }

    check(url, 3, path_with(url, text).as_str(), &mutated.unwrap());
}

/// Checks the decoded segment mutation with the `text` as the decoded segment.
///
/// - A dot-segment is an error, since its octets are still a dot-segment.
/// - The error holds the unchanged URL.
fn check_decoded_segment(url: &WebUrl, text: &str) {
    let mutated: Result<WebUrl, (Error, WebUrl)> = url
        .clone()
        .with_decoded_segment(text)
        .map_err(|error| (error.error(), error.into_value()));
    if matches!(text, "." | "..") {
        assert_eq!(mutated, Err((InvalidPathSegment, url.clone())));
        return;
    }

    let mutated: WebUrl = mutated.unwrap();
    check(
        url,
        3,
        path_with(url, encode(text).as_str()).as_str(),
        &mutated,
    );

    // The added segment decodes to the text that was added.
    let segment: Option<Result<Cow<str>, Error>> = mutated.path().decoded_segments().next_back();
    assert_eq!(segment, Some(Ok(Cow::Borrowed(text))));
}

/// Checks the query mutation with the `text` as the query, which is no query if it is empty.
fn check_query(url: &WebUrl, text: &str) {
    if let Ok(query) = Query::new(text) {
        let mutated: WebUrl = url.clone().with_query(query);
        check(url, 4, text, &mutated);
    } else if text.is_empty() {
        let mutated: WebUrl = url.clone().with_query(None);
        check(url, 4, "", &mutated);
        assert_eq!(mutated.query(), None);
    }
}

/// Checks the fragment mutation with the `text` as the fragment, which is no fragment if empty.
fn check_fragment(url: &WebUrl, text: &str) {
    if let Ok(fragment) = Fragment::new(text) {
        let mutated: WebUrl = url.clone().with_fragment(fragment);
        check(url, 5, text, &mutated);
    } else if text.is_empty() {
        let mutated: WebUrl = url.clone().with_fragment(None);
        check(url, 5, "", &mutated);
        assert_eq!(mutated.fragment(), None);
    }
}

/// Checks the URL string with the `text` as the decoded username & password.
///
/// The string reads back as the same URL, with user info that decodes to the `text`.
fn check_decoded_user_info(url: &WebUrl, text: &str) {
    for password in [None, Some(text)] {
        let written: String = url.to_string_with_decoded_user_info(text, password);
        let (parsed, user_info): (WebUrl, Option<UserInfo>) =
            WebUrl::parse_with_user_info(written.as_bytes()).unwrap();
        assert_eq!(parsed, *url);

        let user_info: UserInfo = user_info.unwrap();
        assert_eq!(user_info.decoded_username(), Ok(Cow::Borrowed(text)));
        assert_eq!(
            user_info.decoded_password(),
            Ok(password.map(Cow::Borrowed))
        );
    }
}
