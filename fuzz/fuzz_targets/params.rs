#![no_main]

use libfuzzer_sys::fuzz_target;
use std::borrow::Cow;
use std::str::FromStr;
use std::string::FromUtf8Error;
use web_url::{Error, Query, QueryParam, WebUrl};

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        // The URL is the first line & the text of a param is the rest, which may have more lines.
        let (url, text) = text.split_once('\n').unwrap_or((text, ""));
        if let Ok(url) = WebUrl::from_str(url) {
            check_text(&url, text);

            // The first & last params of the URL are checked too, so those checks have a match.
            let params: Vec<&str> = params_of(&url);
            for param in params.first().into_iter().chain(params.last()) {
                check_own_param(&url, param);
            }
        }
    }
});

/// Splits the `param` into its name & its optional value, which follows the first '=' char.
fn split_param(param: &str) -> (&str, Option<&str>) {
    match param.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (param, None),
    }
}

/// Gets the params of the `url` as they are in its query, which has none if it is absent.
fn params_of(url: &WebUrl) -> Vec<&str> {
    match url.query() {
        Some(query) => query.value().split('&').collect(),
        None => Vec::default(),
    }
}

/// Parses the `url` with the `params` as its query, which is absent if there are no params.
///
/// The parser is the oracle, so a mutation must normalize the text of a param as the parser does.
fn with_params(url: &WebUrl, params: &[&str]) -> Result<WebUrl, Error> {
    let fragment: &str = url.fragment().map_or("", |fragment| fragment.as_str());
    let query: &str = url.query().map_or("", |query| query.as_str());
    let query_start: usize = url.len() - fragment.len() - query.len();

    let mut text: String = String::from(&url.as_str()[..query_start]);
    if !params.is_empty() {
        text.push('?');
        text.push_str(params.join("&").as_str());
    }
    text.push_str(fragment);
    WebUrl::from_str(text.as_str())
}

/// Replaces the `params` that `is_match` with the `replacement` & gets the number that match.
///
/// - The first match is replaced in its position & the rest are removed.
/// - The `replacement` is added to the end if no param is a match.
/// - The matches are only removed if there is no `replacement`.
fn replaced<'a, M>(
    params: &[&'a str],
    is_match: M,
    mut replacement: Option<&'a str>,
) -> (Vec<&'a str>, usize)
where
    M: Fn(&str) -> bool,
{
    let mut replaced: Vec<&str> = Vec::default();
    let mut matched: usize = 0;
    for &param in params {
        if is_match(param) {
            matched += 1;
            replaced.extend(replacement.take());
        } else {
            replaced.push(param);
        }
    }
    replaced.extend(replacement);
    (replaced, matched)
}

/// Checks that the `mutate` fn gets the `expected` count & leaves the `expected` params.
fn check_mutation<M>(url: &WebUrl, expected: (Vec<&str>, usize), mutate: M)
where
    M: FnOnce(&mut WebUrl) -> usize,
{
    let (params, count) = expected;
    let mut mutated: WebUrl = url.clone();
    assert_eq!(mutate(&mut mutated), count);
    assert_eq!(Ok(mutated), with_params(url, params.as_slice()));
}

/// Checks that the `found` param is the first of the params of the `url` that `is_match`.
///
/// The `has_name` fn of a [QueryParam] must find the same params as `is_match`.
fn check_found<H, M>(url: &WebUrl, found: Option<QueryParam>, has_name: H, is_match: M)
where
    H: Fn(QueryParam) -> bool,
    M: Fn(&str) -> bool,
{
    let params: Vec<&str> = params_of(url);
    let expected: Vec<&str> = params.into_iter().filter(|param| is_match(param)).collect();
    let result: Vec<String> = url
        .query()
        .into_iter()
        .flat_map(Query::params)
        .filter(|param| has_name(*param))
        .map(|param| param.to_string())
        .collect();
    assert_eq!(result, expected);

    let found: Option<String> = found.map(|found| found.to_string());
    assert_eq!(found.as_deref(), expected.first().copied());
}

/// Checks the mutations of the `url` with the `text` as a param & as a decoded param.
fn check_text(url: &WebUrl, text: &str) {
    if let Ok(param) = QueryParam::new(text) {
        check_param(url, param, text);
    }
    let (name, value) = split_param(text);
    check_decoded_param(url, name, value);
}

/// Checks the mutations of the `url` with the `param` that is one of its own params.
///
/// - The `param` is also checked with lowercase hex digits, which must still be a match.
/// - The decoded name & value of the `param` are checked too, if they are valid UTF-8.
fn check_own_param(url: &WebUrl, param: &str) {
    check_text(url, param);
    check_text(url, with_octet_case(param, false).as_str());

    let (name, value) = split_param(param);
    let name: Result<String, FromUtf8Error> = decode(name);
    let value: Result<Option<String>, FromUtf8Error> = value.map(decode).transpose();
    if let (Ok(name), Ok(value)) = (name, value) {
        check_decoded_param(url, name.as_str(), value.as_deref());
    }
}

/// Makes the hex digits of the percent-encoded octets of the valid `text` uppercase or lowercase.
fn with_octet_case(text: &str, uppercase: bool) -> String {
    let mut bytes: Vec<u8> = Vec::from(text);
    for (index, _) in text.match_indices('%') {
        let hex: &mut [u8] = &mut bytes[index + 1..index + 3];
        if uppercase {
            hex.make_ascii_uppercase();
        } else {
            hex.make_ascii_lowercase();
        }
    }
    String::from_utf8(bytes).unwrap()
}

/// Checks if the `param` has the `name` as it is in a URL, which has uppercase hex digits.
fn is_name(param: &str, name: &str) -> bool {
    split_param(param).0 == with_octet_case(name, true)
}

/// Checks the mutations of the `url` with the `param`, which is the `text`.
///
/// A param is matched by its name as it is, with the hex digits of an octet in either letter case.
fn check_param(url: &WebUrl, param: QueryParam, text: &str) {
    let name: &str = param.name();
    let is_match = |other: &str| is_name(other, name);
    let params: Vec<&str> = params_of(url);

    let found: Option<QueryParam> = url.query().and_then(|query| query.param(name));
    check_found(url, found, |param| param.is_name(name), is_match);

    let added: Vec<&str> = [params.as_slice(), &[text]].concat();
    check_mutation(url, (added, 0), |url| {
        url.add_param(param);
        0
    });
    let expected: (Vec<&str>, usize) = replaced(params.as_slice(), is_match, None);
    check_mutation(url, expected, |url| url.remove_params(name));
    let expected: (Vec<&str>, usize) = replaced(params.as_slice(), is_match, Some(text));
    check_mutation(url, expected, |url| url.replace_params(param));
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

/// Decodes the form-encoded `text` of a valid param, in which a '+' char is a space.
///
/// # WHATWG
/// <https://url.spec.whatwg.org/#application/x-www-form-urlencoded>
///
/// # Errors
/// - [FromUtf8Error] if the decoded text is not valid UTF-8.
fn decode(text: &str) -> Result<String, FromUtf8Error> {
    let mut decoded: Vec<u8> = Vec::default();
    let mut rest: &str = text;
    while let Some(c) = rest.bytes().next() {
        let len: usize = if c == b'%' { 3 } else { 1 };
        decoded.push(match c {
            b'%' => u8::from_str_radix(&rest[1..3], 16).unwrap(),
            b'+' => b' ',
            _ => c,
        });
        rest = &rest[len..];
    }
    String::from_utf8(decoded)
}

/// Checks if the `param` has the decoded `name`.
///
/// A name that does not decode to valid UTF-8 is never the `name`.
fn is_decoded_name(param: &str, name: &str) -> bool {
    decode(split_param(param).0).is_ok_and(|decoded| decoded == name)
}

/// Gets the text of a param with the `name` & `value` percent-encoded.
fn encoded_param(name: &str, value: Option<&str>) -> String {
    match value {
        Some(value) => format!("{}={}", encode(name), encode(value)),
        None => encode(name),
    }
}

/// Checks the mutations of the `url` with the decoded `name` & `value` of a param.
///
/// A param is matched by its decoded name & is written with its name & value percent-encoded.
fn check_decoded_param(url: &WebUrl, name: &str, value: Option<&str>) {
    let is_match = |other: &str| is_decoded_name(other, name);
    let params: Vec<&str> = params_of(url);
    let text: String = encoded_param(name, value);
    let text: &str = text.as_str();

    let found: Option<QueryParam> = url.query().and_then(|query| query.decoded_param(name));
    check_found(url, found, |param| param.is_decoded_name(name), is_match);

    let added: Vec<&str> = [params.as_slice(), &[text]].concat();
    check_mutation(url, (added, 0), |url| {
        url.add_decoded_param(name, value);
        0
    });
    let expected: (Vec<&str>, usize) = replaced(params.as_slice(), is_match, None);
    check_mutation(url, expected, |url| url.remove_decoded_params(name));
    let expected: (Vec<&str>, usize) = replaced(params.as_slice(), is_match, Some(text));
    check_mutation(url, expected, |url| url.replace_decoded_params(name, value));

    check_decoded(&url.clone().with_decoded_param(name, value), name, value);
}

/// Checks that the last param of the `url` decodes to the `name` & `value` that were added.
fn check_decoded(url: &WebUrl, name: &str, value: Option<&str>) {
    let param: QueryParam = url.query().unwrap().params().next_back().unwrap();
    assert_eq!(param.decoded_name(), Ok(Cow::Borrowed(name)));
    assert_eq!(param.decoded_value(), Ok(value.map(Cow::Borrowed)));
}
