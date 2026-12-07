//! Tests the parsing of every combination of a set of URL pieces.

use std::str::FromStr;
use web_url::Error::{
    InvalidFragment, InvalidHost, InvalidPath, InvalidPort, InvalidQuery, InvalidScheme,
    UserInfoNotSupported,
};
use web_url::{Error, ValueError, WebUrl};

/// A piece of a URL & the result of parsing a URL that has it.
///
/// The result is the normalized piece, or the error of a piece that is not valid.
type Piece = (&'static str, Result<&'static str, Error>);

/// The parts of a normalized URL, in URL order.
type Parts = [&'static str; 6];

/// The schemes, with the `://` that follows a scheme.
const SCHEMES: &[Piece] = &[
    ("http://", Ok("http://")),
    ("HTTP://", Ok("http://")),
    ("A+b-C.d2://", Ok("a+b-c.d2://")),
    ("://", Err(InvalidScheme)),
    ("1a://", Err(InvalidScheme)),
];

const HOSTS: &[Piece] = &[
    ("host", Ok("host")),
    ("HOST.Example", Ok("host.example")),
    ("127.0.0.1", Ok("127.0.0.1")),
    ("[::1]", Ok("[::1]")),
    // The canonical form of an IP address may be shorter, longer, or the same length.
    ("[0:0:0:0:0:0:0:1]", Ok("[::1]")),
    ("[::FFFF:0:0]", Ok("[::ffff:0.0.0.0]")),
    ("[::FFFF:102:304]", Ok("[::ffff:1.2.3.4]")),
    // Underscores are valid in a domain name.
    ("my_service", Ok("my_service")),
    ("", Err(InvalidHost)),
    ("ho st", Err(InvalidHost)),
    // A final label that is a hex number is not a domain name.
    ("0x7f000001", Err(InvalidHost)),
    // The octal & short forms of an IPv4 address are rejected.
    ("010.0.0.1", Err(InvalidHost)),
    ("127.1", Err(InvalidHost)),
    // A trailing dot is rejected rather than removed.
    ("host.example.", Err(InvalidHost)),
    ("[::1", Err(InvalidHost)),
    ("user@host", Err(UserInfoNotSupported)),
];

/// The ports, with the ':' that precedes a port.
const PORTS: &[Piece] = &[
    ("", Ok("")),
    (":", Ok("")),
    (":80", Ok(":80")),
    (":0080", Ok(":80")),
    (":00000", Ok(":0")),
    (":65535", Ok(":65535")),
    (":65536", Err(InvalidPort)),
    (":x", Err(InvalidPort)),
];

const PATHS: &[Piece] = &[
    ("", Ok("/")),
    ("/", Ok("/")),
    ("/a//b", Ok("/a//b")),
    ("/a:b@c", Ok("/a:b@c")),
    ("/a/../b/./", Ok("/b/")),
    ("/%2e%2E/a", Ok("/a")),
    ("/%7euser/%41", Ok("/~user/A")),
    ("/a%2fb/%c3%A9", Ok("/a%2Fb/%C3%A9")),
    ("/a b", Err(InvalidPath)),
    ("/%zz", Err(InvalidPath)),
];

/// The queries, with the '?' that precedes a query.
const QUERIES: &[Piece] = &[
    ("", Ok("")),
    ("?", Ok("?")),
    ("?a=1&b", Ok("?a=1&b")),
    ("?%7e=%2f", Ok("?%7E=%2F")),
    ("?a@b:c/../d?e", Ok("?a@b:c/../d?e")),
    ("?a b", Err(InvalidQuery)),
    ("?%2", Err(InvalidQuery)),
];

/// The fragments, with the '#' that precedes a fragment.
const FRAGMENTS: &[Piece] = &[
    ("", Ok("")),
    ("#", Ok("#")),
    ("#%c3%a9:~:text=a%2db", Ok("#%C3%A9:~:text=a%2Db")),
    ("#a@b:c/./d?e", Ok("#a@b:c/./d?e")),
    ("#a b", Err(InvalidFragment)),
    ("#a#b", Err(InvalidFragment)),
];

/// The pieces of each part of a URL, in URL order.
const PIECES: [&[Piece]; 6] = [SCHEMES, HOSTS, PORTS, PATHS, QUERIES, FRAGMENTS];

/// Gets the number of URLs, which is every combination of one piece for each part.
fn url_count() -> usize {
    PIECES.iter().map(|pieces| pieces.len()).product()
}

/// Gets the URL at the `index` with its expected result.
///
/// - The result is the parts of the normalized URL, which are the normalized pieces.
/// - The error is the one of the first piece that is not valid, since a URL is parsed in order.
fn url_at(mut index: usize) -> (String, Result<Parts, Error>) {
    let mut url: String = String::default();
    let mut expected: Result<Parts, Error> = Ok(Parts::default());
    for (part, pieces) in PIECES.iter().enumerate() {
        let (piece, normalized) = pieces[index % pieces.len()];
        index /= pieces.len();

        url.push_str(piece);
        expected = expected.and_then(|mut parts| {
            parts[part] = normalized?;
            Ok(parts)
        });
    }
    (url, expected)
}

/// Gets the parts of the `url` from its properties, in URL order.
fn parts_of(url: &WebUrl) -> [String; 6] {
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

/// Parses a URL from its text with one of the parse fns.
type Parse = fn(&str) -> Result<WebUrl, Error>;

/// The parse fns that read a URL from borrowed text, with their names.
const PARSERS: &[(&str, Parse)] = &[
    ("from_str", |text| WebUrl::from_str(text)),
    ("try_from", |text| WebUrl::try_from(text)),
    ("parse", |text| WebUrl::parse(text.as_bytes())),
];

/// Gets the expected result of `parse_with_user_info` for the `input`.
///
/// The `user@` of the host piece is split off & the URL that is left is parsed as usual.
fn expected_with_user_info(
    input: &str,
    expected: Result<Parts, Error>,
) -> Result<(String, Option<&'static str>), Error> {
    match input.split_once("://user@") {
        Some((scheme, rest)) => {
            let url: String = format!("{}://{}", scheme, rest);
            WebUrl::from_str(url.as_str()).map(|url| (String::from(url), Some("user")))
        }
        None => expected.map(|parts| (parts.concat(), None)),
    }
}

#[test]
fn parse() {
    for index in 0..url_count() {
        let (input, expected) = url_at(index);
        let expected: Result<String, Error> = expected.map(|parts| parts.concat());
        for (name, parse) in PARSERS {
            let result: Result<String, Error> = parse(input.as_str()).map(String::from);
            assert_eq!(result, expected, "{} input={}", name, input);
        }
    }
}

#[test]
fn parse_with_user_info() {
    for index in 0..url_count() {
        let (input, expected) = url_at(index);
        let expected: Result<(String, Option<&str>), Error> =
            expected_with_user_info(input.as_str(), expected);

        let result: Result<(String, Option<&str>), Error> =
            WebUrl::parse_with_user_info(input.as_bytes()).map(|(url, user_info)| {
                let password: Option<&str> = user_info.and_then(|user_info| user_info.password());
                assert_eq!(password, None, "input={}", input);
                (
                    String::from(url),
                    user_info.map(|user_info| user_info.username()),
                )
            });
        assert_eq!(result, expected, "input={}", input);
    }
}

#[test]
fn parse_string() {
    for index in 0..url_count() {
        let (input, expected) = url_at(index);
        let expected: Result<String, (Error, &str)> = expected
            .map(|parts| parts.concat())
            .map_err(|error| (error, input.as_str()));

        // The string is rewritten in place when it can be & is returned as it was on an error.
        let result: Result<WebUrl, ValueError<String>> = WebUrl::try_from(input.clone());
        let result: Result<String, (Error, &str)> = match result.as_ref() {
            Ok(url) => Ok(String::from(url.as_str())),
            Err(error) => Err((error.error(), error.value().as_str())),
        };
        assert_eq!(result, expected, "input={}", input);
    }
}

#[test]
fn parse_parts() {
    for index in 0..url_count() {
        let (input, expected) = url_at(index);
        if let Ok(expected) = expected {
            let url: WebUrl = WebUrl::from_str(input.as_str()).unwrap();
            assert_eq!(parts_of(&url), expected, "input={}", input);
        }
    }
}

#[test]
fn parse_normalized() {
    for index in 0..url_count() {
        let (input, expected) = url_at(index);
        if let Ok(expected) = expected {
            // A normalized URL is parsed without a change & has the same parts.
            let normalized: String = expected.concat();
            let url: WebUrl = WebUrl::from_str(normalized.as_str()).unwrap();
            assert_eq!(url.as_str(), normalized, "input={}", input);
            assert_eq!(parts_of(&url), expected, "input={}", input);

            let url: WebUrl = WebUrl::try_from(normalized.clone()).unwrap();
            assert_eq!(url.as_str(), normalized, "input={}", input);
        }
    }
}
