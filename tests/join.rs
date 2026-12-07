//! Tests the resolution of every combination of a set of reference pieces.

use std::str::FromStr;
use web_url::{ParseError, WebUrl};

const BASES: &[&str] = &[
    "http://a/b/c/d;p?q",
    "https://host:8443",
    "s://[::1]/a/b/?q/r#f",
    "http://h/a/b%2Fc?q#f",
    "http://h//a//?#",
];

/// The starts of a reference, which are a scheme, an authority, or both.
const STARTS: &[&str] = &[
    "",
    "//other",
    "//OTHER:0080",
    "//[0:0:0:0:0:0:0:1]",
    "//",
    "//user@other",
    "s://x",
    "http:",
    ":",
];

const PATHS: &[&str] = &[
    "",
    "/",
    "g",
    "g/",
    "/g",
    "./g",
    "../g",
    "../../../g/.",
    "/../g",
    ".",
    "..",
    "%2e%2E/g",
    "g/../%7eh/%2f",
    ";x",
    "g:h",
    "./g:h",
    "g h",
];

/// The queries of a reference, with the '?' that precedes a query.
const QUERIES: &[&str] = &["", "?", "?y", "?y:%7e/../x", "?y z"];

/// The fragments of a reference, with the '#' that precedes a fragment.
const FRAGMENTS: &[&str] = &["", "#", "#s", "#s:%7e/../x", "#s#t"];

/// The pieces of each part of a reference, in the order they are in a reference.
const PIECES: [&[&str]; 4] = [STARTS, PATHS, QUERIES, FRAGMENTS];

/// Gets the number of references, which is every combination of one piece for each part.
fn reference_count() -> usize {
    PIECES.iter().map(|pieces| pieces.len()).product()
}

/// Gets the reference at the `index`.
fn reference_at(mut index: usize) -> String {
    let mut reference: String = String::default();
    for pieces in PIECES {
        reference.push_str(pieces[index % pieces.len()]);
        index /= pieces.len();
    }
    reference
}

/// Splits the `text` at its first `c` char, which starts the second part.
fn split_at_char(text: &str, c: char) -> (&str, &str) {
    text.split_at(text.find(c).unwrap_or(text.len()))
}

/// Splits the `reference` into its authority, path, query, & fragment.
///
/// - Each part keeps its `//`, '?', or '#' prefix, so a part is only empty when it is absent.
/// - A scheme is left in the path, where its ':' char is in the first segment.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#appendix-B>
fn split_reference(reference: &str) -> [&str; 4] {
    let (rest, fragment) = split_at_char(reference, '#');
    let (rest, query) = split_at_char(rest, '?');
    let path_start: usize = match rest.strip_prefix("//") {
        Some(authority) => 2 + authority.find('/').unwrap_or(authority.len()),
        None => 0,
    };
    let (authority, path) = rest.split_at(path_start);
    [authority, path, query, fragment]
}

/// Gets the authority of the `base` URL from its properties, with the `//` prefix.
fn authority_of(base: &WebUrl) -> String {
    match base.port() {
        Some(port) => format!("//{}:{}", base.host_str(), port),
        None => format!("//{}", base.host_str()),
    }
}

/// Merges the `path` of a reference with the `base_path`, which loses its last segment.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-5.2.3>
fn merge(base_path: &str, path: &str) -> String {
    let (kept, _) = base_path.rsplit_once('/').unwrap();
    format!("{}/{}", kept, path)
}

/// Resolves the `path` & `query` of a reference against the `base` URL.
///
/// - A reference with an `authority` or an absolute `path` keeps its own path.
/// - A reference with neither a path nor a `query` keeps the path & query of the `base` URL.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-5.2.2>
fn resolve_path<'a>(
    base: &'a WebUrl,
    authority: &str,
    path: &str,
    query: &'a str,
) -> (String, &'a str) {
    let base_path: &str = base.path().as_str();
    if !authority.is_empty() || path.starts_with('/') {
        (String::from(path), query)
    } else if !path.is_empty() {
        (merge(base_path, path), query)
    } else if !query.is_empty() {
        (String::from(base_path), query)
    } else {
        let base_query: &str = base.query().map_or("", |query| query.as_str());
        (String::from(base_path), base_query)
    }
}

/// Resolves the `reference` against the `base` URL with the algorithm of the RFC.
///
/// - The target is built from the properties of the `base` URL rather than from its string.
/// - The target is not normalized & may not be valid, which is left to the parser.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-5.2.2>
fn resolve(base: &WebUrl, reference: &str) -> String {
    let [authority, path, query, fragment]: [&str; 4] = split_reference(reference);
    if authority.is_empty() && path.split('/').next().unwrap().contains(':') {
        // The reference has a scheme, so it is a URL on its own.
        return String::from(reference);
    }

    let (path, query): (String, &str) = resolve_path(base, authority, path, query);
    let authority: String = if authority.is_empty() {
        authority_of(base)
    } else {
        String::from(authority)
    };

    format!(
        "{}:{}{}{}{}",
        base.scheme(),
        authority,
        path,
        query,
        fragment
    )
}

#[test]
fn join() {
    for base in BASES {
        let base: WebUrl = WebUrl::from_str(base).unwrap();
        for index in 0..reference_count() {
            let reference: String = reference_at(index);
            let target: String = resolve(&base, reference.as_str());
            let expected: Result<WebUrl, ParseError> = WebUrl::from_str(target.as_str());

            let result: Result<WebUrl, ParseError> = base.join(reference.as_str());
            assert_eq!(result, expected, "base={} reference={}", base, reference);
        }
    }
}

#[test]
fn join_normalized() {
    for base in BASES {
        let base: WebUrl = WebUrl::from_str(base).unwrap();
        for index in 0..reference_count() {
            let reference: String = reference_at(index);
            if let Ok(url) = base.join(reference.as_str()) {
                // A resolved URL is normalized, so it is parsed without a change.
                let parsed: Result<WebUrl, ParseError> = WebUrl::from_str(url.as_str());
                assert_eq!(
                    parsed.as_ref().map(WebUrl::as_str),
                    Ok(url.as_str()),
                    "base={} reference={}",
                    base,
                    reference
                );

                // A URL is a reference to itself, whatever the base URL is.
                let joined: Result<WebUrl, ParseError> = base.join(url.as_str());
                assert_eq!(joined, Ok(url), "base={} reference={}", base, reference);
            }
        }
    }
}
