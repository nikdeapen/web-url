#![no_main]

use libfuzzer_sys::fuzz_target;
use std::str::FromStr;
use web_url::{Error, WebUrl};

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        // The base URL is the first line & the reference is the rest, which may have more lines.
        let (base, reference) = text.split_once('\n').unwrap_or((text, ""));
        if let Ok(base) = WebUrl::from_str(base) {
            check_join(&base, reference);
        }
    }
});

/// Checks that the `reference` is resolved against the `base` URL as the RFC resolves it.
fn check_join(base: &WebUrl, reference: &str) {
    // The target is parsed, so the resolved URL is normalized or has the error of the target.
    let target: String = resolve(base, reference);
    let expected: Result<WebUrl, Error> = WebUrl::from_str(target.as_str());
    let result: Result<WebUrl, Error> = base.join(reference);
    assert_eq!(result, expected);

    if let Ok(url) = result {
        // A URL is a reference to itself, whatever the base URL is.
        assert_eq!(base.join(url.as_str()).as_ref(), Ok(&url));

        // The fragment is the one of the reference, never the one of the base URL.
        assert_eq!(url.fragment().is_some(), reference.contains('#'));
    }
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
