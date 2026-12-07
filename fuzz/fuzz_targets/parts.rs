#![no_main]

use libfuzzer_sys::fuzz_target;
use std::borrow::Cow;
use std::fmt::Debug;
use std::str::FromStr;
use web_url::Error::{
    InvalidFragment, InvalidPath, InvalidQuery, InvalidQueryParam, InvalidScheme, InvalidUserInfo,
    InvalidUtf8,
};
use web_url::{Error, Fragment, Path, Query, QueryParam, Scheme, UserInfo, WebUrl};

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        check_scheme(text);
        check_path(text);
        check_query(text);
        check_fragment(text);
        check_param(text);
        check_user_info(text);
    }
});

/// Checks if the `text` is valid chars, with whole percent-encoded octets.
///
/// - The valid chars are the letters, the digits, & the `-._~!$&'()*+,;=:@/?` chars.
/// - A '%' char starts an octet, which is the '%' char & then two hex digits.
fn is_valid(text: &str) -> bool {
    let mut rest: &[u8] = text.as_bytes();
    while let Some((c, after)) = rest.split_first() {
        rest = match c {
            b'%' if after.len() >= 2 && after[..2].iter().all(u8::is_ascii_hexdigit) => &after[2..],
            b'%' => return false,
            _ if c.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/?".contains(c) => after,
            _ => return false,
        };
    }
    true
}

/// Decodes the percent-encoded octets of the valid `text`.
///
/// A '+' char is a space if the text is `form` encoded.
///
/// # Errors
/// - [Error::InvalidUtf8] if the decoded text is not valid UTF-8.
fn decode(text: &str, form: bool) -> Result<Cow<'static, str>, Error> {
    let mut decoded: Vec<u8> = Vec::default();
    let mut rest: &str = text;
    while let Some(c) = rest.bytes().next() {
        let len: usize = if c == b'%' { 3 } else { 1 };
        decoded.push(match c {
            b'%' => u8::from_str_radix(&rest[1..3], 16).unwrap(),
            b'+' if form => b' ',
            _ => c,
        });
        rest = &rest[len..];
    }
    let decoded: Option<String> = String::from_utf8(decoded).ok();
    decoded.map(Cow::Owned).ok_or(InvalidUtf8)
}

/// Splits the `text` at its first `c` char, which starts neither part.
fn split_once(text: &str, c: char) -> (&str, Option<&str>) {
    match text.split_once(c) {
        Some((before, after)) => (before, Some(after)),
        None => (text, None),
    }
}

/// Checks that the `iter` has the `expected` items from both of its ends.
fn check_iter<T, I>(iter: I, expected: &[T])
where
    T: PartialEq + Debug,
    I: DoubleEndedIterator<Item = T> + Clone,
{
    let forward: Vec<T> = iter.clone().collect();
    assert_eq!(forward, expected);

    let mut backward: Vec<T> = iter.rev().collect();
    backward.reverse();
    assert_eq!(backward, expected);
}

/// Checks the scheme of the `text`, which is a letter & then letters, digits, & `+-.` chars.
///
/// A scheme must also be lowercase, unless the letter case is ignored.
fn check_scheme(text: &str) {
    let lowercase: bool = !text.bytes().any(|c| c.is_ascii_uppercase());
    let valid: bool = text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    assert_eq!(Scheme::is_valid_ignore_case(text), valid);
    assert_eq!(Scheme::is_valid(text), valid && lowercase);

    let scheme: Result<Scheme, Error> = Scheme::new(text);
    let expected: Result<&str, Error> = if valid && lowercase {
        Ok(text)
    } else {
        Err(InvalidScheme)
    };
    assert_eq!(scheme.map(Scheme::as_str), expected);
    assert_eq!(
        scheme.map(|scheme| scheme.to_string()),
        expected.map(String::from)
    );
    assert_eq!(Scheme::try_from(text), scheme);
}

/// Checks the path of the `text`, which is a '/' char & then valid chars but the '?' char.
fn check_path(text: &str) {
    let valid: bool = text.starts_with('/') && !text.contains('?') && is_valid(text);
    assert_eq!(Path::is_valid(text), valid);

    let path: Result<Path, Error> = Path::new(text);
    let expected: Result<&str, Error> = if valid { Ok(text) } else { Err(InvalidPath) };
    assert_eq!(path.map(Path::as_str), expected);
    assert_eq!(Path::try_from(text), path);

    if let Ok(path) = path {
        assert_eq!(path.value(), &text[1..]);
        assert_eq!(path.to_string(), text);
        check_segments(path);
    }
}

/// Checks the segments of the `path`, which are the pieces between its '/' chars.
///
/// An encoded '/' char stays in its segment & a '+' char is not a space.
fn check_segments(path: Path) {
    let segments: Vec<&str> = path.value().split('/').collect();
    check_iter(path.segments(), segments.as_slice());
    check_iter(path.into_iter(), segments.as_slice());

    let decoded: Vec<Result<Cow<str>, Error>> = segments
        .iter()
        .map(|segment| decode(segment, false))
        .collect();
    check_iter(path.decoded_segments(), decoded.as_slice());
}

/// Checks the query of the `text`, which is a '?' char & then valid chars.
fn check_query(text: &str) {
    let valid: bool = text.starts_with('?') && is_valid(text);
    assert_eq!(Query::is_valid(text), valid);

    let query: Result<Query, Error> = Query::new(text);
    let expected: Result<&str, Error> = if valid { Ok(text) } else { Err(InvalidQuery) };
    assert_eq!(query.map(Query::as_str), expected);
    assert_eq!(Query::try_from(text), query);

    if let Ok(query) = query {
        assert_eq!(query.value(), &text[1..]);
        assert_eq!(query.to_string(), text);

        // A query always has a param, since the text between two '&' chars may be empty.
        let params: Vec<QueryParam> = query.value().split('&').map(to_param).collect();
        check_iter(query.params(), params.as_slice());
        check_iter(query.into_iter(), params.as_slice());
    }
}

/// Gets the param of the `text`, which is valid since it is from a valid query.
fn to_param(text: &str) -> QueryParam<'_> {
    QueryParam::new(text).unwrap()
}

/// Checks the fragment of the `text`, which is a '#' char & then valid chars.
fn check_fragment(text: &str) {
    let valid: bool = text.starts_with('#') && is_valid(&text[1..]);
    assert_eq!(Fragment::is_valid(text), valid);

    let fragment: Result<Fragment, Error> = Fragment::new(text);
    let expected: Result<&str, Error> = if valid {
        Ok(text)
    } else {
        Err(InvalidFragment)
    };
    assert_eq!(fragment.map(Fragment::as_str), expected);
    assert_eq!(Fragment::try_from(text), fragment);

    if let Ok(fragment) = fragment {
        assert_eq!(fragment.value(), &text[1..]);
        assert_eq!(fragment.to_string(), text);
        assert_eq!(fragment.decoded_value(), decode(&text[1..], false));
    }
}

/// Checks the param of the `text`, which is valid chars but the '&' char.
///
/// - The name is before the first '=' char, so it does not have one.
/// - The value is after the first '=' char, so it may have one.
fn check_param(text: &str) {
    let valid: bool = is_valid(text) && !text.contains('&');
    assert_eq!(QueryParam::is_valid(text), valid);
    assert_eq!(QueryParam::is_valid_value(text), valid);
    assert_eq!(
        QueryParam::is_valid_name(text),
        valid && !text.contains('=')
    );

    let (name, value): (&str, Option<&str>) = split_once(text, '=');
    let param: Result<QueryParam, Error> = QueryParam::new(text);
    let expected: Result<(&str, Option<&str>), Error> = if valid {
        Ok((name, value))
    } else {
        Err(InvalidQueryParam)
    };
    assert_eq!(param.map(|param| (param.name(), param.value())), expected);
    assert_eq!(QueryParam::from_parts(name, value), param);
    assert_eq!(QueryParam::try_from(text), param);

    if let Ok(param) = param {
        check_decoded(param, text);
    }
}

/// Checks the display & the decoded name & value of the `param`, which is the `text`.
///
/// A '+' char is a space in the name & in the value.
fn check_decoded(param: QueryParam, text: &str) {
    assert_eq!(param.to_string(), text);
    assert_eq!(param.decoded_name(), decode(param.name(), true));

    let value: Option<Result<Cow<str>, Error>> = param.value().map(|value| decode(value, true));
    assert_eq!(param.decoded_value(), value.transpose());
}

/// Checks the user info of the `text`, which is valid chars but the '/', '?', & '@' chars.
///
/// - The username is before the first ':' char, so it does not have one.
/// - The password is after the first ':' char, so it may have one.
fn check_user_info(text: &str) {
    let valid: bool = check_user_info_is_valid(text);
    let (username, password): (&str, Option<&str>) = split_once(text, ':');
    let user_info: Result<UserInfo, Error> = UserInfo::new(text);
    let expected: Result<(&str, Option<&str>), Error> =
        valid.then_some((username, password)).ok_or(InvalidUserInfo);
    let result: Result<(&str, Option<&str>), Error> =
        user_info.map(|user_info| (user_info.username(), user_info.password()));
    assert_eq!(result, expected);
    assert_eq!(UserInfo::from_parts(username, password), user_info);
    assert_eq!(UserInfo::try_from(text), user_info);

    if let Ok(user_info) = user_info {
        check_user_info_use(user_info);
    }
}

/// Checks the validity checks of the user info `text` & gets whether it is valid.
fn check_user_info_is_valid(text: &str) -> bool {
    let valid: bool = is_valid(text) && !text.contains(['/', '?', '@']);
    assert_eq!(UserInfo::is_valid(text), valid);
    assert_eq!(UserInfo::is_valid_password(text), valid);
    assert_eq!(
        UserInfo::is_valid_username(text),
        valid && !text.contains(':')
    );
    valid
}

/// Checks the decoded text of the `user_info` & that it is read back from a URL with it.
///
/// A '+' char is not a space, since the user info is not form-encoded.
fn check_user_info_use(user_info: UserInfo) {
    assert_eq!(
        user_info.decoded_username(),
        decode(user_info.username(), false)
    );
    let password: Option<Result<Cow<str>, Error>> =
        user_info.password().map(|password| decode(password, false));
    assert_eq!(user_info.decoded_password(), password.transpose());

    let url: WebUrl = WebUrl::from_str("http://host/").unwrap();
    let text: String = user_info.to_url_string(&url);
    let parsed: Result<(WebUrl, Option<UserInfo>), Error> =
        WebUrl::parse_with_user_info(text.as_bytes());
    assert_eq!(parsed, Ok((url, Some(user_info))));
}
