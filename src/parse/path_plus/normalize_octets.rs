use crate::is_unreserved;
use crate::parse::is_valid_chars;
use alloc::string::String;
use enc::hex::HexDecoder;

/// Gets the length of the `text` with the octets of its unreserved chars decoded.
///
/// - A decoded octet is two chars shorter.
/// - The `text` must be valid, so each of its '%' chars starts an octet.
pub(crate) fn decoded_unreserved_len(text: &str) -> usize {
    debug_assert!(is_valid_chars(text.as_bytes(), ""));

    let mut len: usize = text.len();
    let mut rest: &str = text;
    while let Some((_, octet, after)) = split_octet(rest) {
        if is_unreserved(decode_octet(octet)) {
            len -= 2;
        }
        rest = after;
    }
    len
}

/// Writes the `text` to `out` with the octets of its unreserved chars decoded.
///
/// - Any other octet is written as it is, so its hex digits keep their letter case.
/// - The `text` must be valid, so each of its '%' chars starts an octet.
///
/// # RFC 3986
/// The octet of an unreserved char is equivalent to the char & is normalized to it.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.2>
pub(crate) fn write_decoded_unreserved(text: &str, out: &mut String) {
    debug_assert!(is_valid_chars(text.as_bytes(), ""));

    let mut rest: &str = text;
    while let Some((before, octet, after)) = split_octet(rest) {
        out.push_str(before);
        let decoded: u8 = decode_octet(octet);
        if is_unreserved(decoded) {
            out.push(decoded as char);
        } else {
            out.push_str(octet);
        }
        rest = after;
    }
    out.push_str(rest);
}

/// Checks if the `text` is the `valid` text, ignoring the letter case of an octet's hex digits.
///
/// - The `valid` text must be valid, so each of its '%' chars starts an octet.
/// - The `text` may be any text.
///
/// # RFC 3986
/// The hex digits of an octet are equivalent in either letter case.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-2.1>
pub(crate) fn eq_ignore_octet_case(valid: &str, text: &str) -> bool {
    debug_assert!(is_valid_chars(valid.as_bytes(), ""));

    // The count of the hex digits still to come in the current octet.
    let mut hex_digits: usize = 0;
    valid.len() == text.len()
        && valid.bytes().zip(text.bytes()).all(|(a, b)| {
            if hex_digits != 0 {
                hex_digits -= 1;
                a.eq_ignore_ascii_case(&b)
            } else {
                hex_digits = if a == b'%' { 2 } else { 0 };
                a == b
            }
        })
}

/// Checks if any percent-encoded octet of the `text` has a lowercase hex digit.
///
/// Most text has no octet, which is ruled out with a single search for the '%' char.
pub(crate) fn has_lowercase_octet(text: &str) -> bool {
    text.contains('%') && find_lowercase_octet(text.as_bytes()).is_some()
}

/// Makes the hex digits of the percent-encoded octets of the `text` uppercase.
///
/// - The `text` must be valid, so each of its '%' chars starts an octet.
/// - Most text has no octet, which is ruled out with a single search for the '%' char.
///
/// # RFC 3986
/// The hex digits are equivalent in either letter case & are normalized to uppercase.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.1>
pub(crate) fn make_octets_uppercase(text: &mut str) {
    if !text.contains('%') {
        return;
    }

    let mut start: usize = 0;
    while let Some(at) = find_lowercase_octet(&text.as_bytes()[start..]) {
        let end: usize = start + at + 3;
        text[start + at..end].make_ascii_uppercase();
        start = end;
    }
}

/// Finds the index of the first percent-encoded octet of the `text` with a lowercase hex digit.
///
/// The chars are read one at a time & an octet is read whole.
fn find_lowercase_octet(text: &[u8]) -> Option<usize> {
    let mut rest: &[u8] = text;
    while let [first, after @ ..] = rest {
        if let (b'%', [high, low, after @ ..]) = (*first, after) {
            if high.is_ascii_lowercase() || low.is_ascii_lowercase() {
                return Some(text.len() - rest.len());
            }
            rest = after;
        } else {
            rest = after;
        }
    }
    None
}

/// Splits the `text` at its first percent-encoded octet.
///
/// - The parts are the text before the octet, the octet with its '%' char, & the text after it.
/// - The split is `None` when the `text` has no octet.
fn split_octet(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_at(find_octet(text)?);
    let (octet, after) = rest.split_at_checked(3)?;
    Some((before, octet, after))
}

/// Finds the index of the first percent-encoded octet in the `text`.
fn find_octet(text: &str) -> Option<usize> {
    text.as_bytes().iter().position(|c| *c == b'%')
}

/// Decodes the `octet`, which is a '%' char & two hex digits.
fn decode_octet(octet: &str) -> u8 {
    let octet: &[u8] = octet.as_bytes();
    HexDecoder::decode_bytes(octet[1], octet[2])
}

#[cfg(test)]
mod tests {
    use crate::parse::{
        Octets, decoded_unreserved_len, eq_ignore_octet_case, has_lowercase_octet,
        make_octets_uppercase, write_decoded_unreserved,
    };
    use std::string::String;

    #[test]
    fn decoded_unreserved() {
        let test_cases: &[(&str, &str)] = &[
            ("", ""),
            ("abc", "abc"),
            // The octet of an unreserved char is the char itself.
            ("%41%5A%61%7A%30%39", "AZaz09"),
            ("%2D%2E%5F%7E", "-._~"),
            ("%2d%2e%5f%7e", "-._~"),
            ("a%62c", "abc"),
            // Any other octet is written as it is.
            ("%20", "%20"),
            ("%2f%2F", "%2f%2F"),
            ("%c3%A9", "%c3%A9"),
            ("%00%7f%ff", "%00%7f%ff"),
            // The chars that are next to the unreserved chars are still encoded.
            ("%2C%2F%3A%40%5B%60%7B%7F", "%2C%2F%3A%40%5B%60%7B%7F"),
            // The '%' char is never decoded, so an octet is never decoded twice.
            ("%25", "%25"),
            ("%2541", "%2541"),
            ("%257e", "%257e"),
            ("a%7Eb%2fc%41", "a~b%2fcA"),
        ];
        for (text, expected) in test_cases {
            let mut result: String = String::from("/");
            write_decoded_unreserved(text, &mut result);
            assert_eq!(&result[1..], *expected, "text={}", text);

            // The length must match what is written exactly; it sizes the URL allocation.
            assert_eq!(
                decoded_unreserved_len(text),
                expected.len(),
                "text={}",
                text
            );

            // The counted octets must give the same length; they size a path with no dot-segment.
            let octets: Octets = Octets::of(text);
            assert_eq!(
                text.len() - 2 * octets.unreserved,
                expected.len(),
                "text={}",
                text
            );

            // Decoded text has no octet of an unreserved char left to decode.
            let mut again: String = String::default();
            write_decoded_unreserved(expected, &mut again);
            assert_eq!(again, *expected, "text={}", text);
            let octets: Octets = Octets::of(expected);
            assert_eq!(octets.unreserved, 0, "text={}", text);
        }
    }

    #[test]
    fn octets_uppercase() {
        let test_cases: &[(&str, &str)] = &[
            ("", ""),
            ("abc", "abc"),
            ("%2F", "%2F"),
            ("%2f", "%2F"),
            ("%c3%a9", "%C3%A9"),
            ("%aB%Cd", "%AB%CD"),
            // Only the hex digits of an octet are changed.
            ("abc%2fdef", "abc%2Fdef"),
            ("%25af", "%25af"),
            ("a%2fb%3ac", "a%2Fb%3Ac"),
            ("?a=%c3%a9&b=c#%e2%9c%93", "?a=%C3%A9&b=c#%E2%9C%93"),
        ];
        for (text, expected) in test_cases {
            let mut result: String = String::from(*text);
            make_octets_uppercase(result.as_mut_str());
            assert_eq!(result, *expected, "text={}", text);

            // A lowercase hex digit is found exactly when there is one to change.
            assert_eq!(has_lowercase_octet(text), text != expected, "text={}", text);
            assert!(!has_lowercase_octet(expected), "text={}", text);

            // None of these octets is of an unreserved char, so the path octets find the same.
            let octets: Octets = Octets::of(text);
            assert_eq!(octets.has_lowercase, text != expected, "text={}", text);
            let octets: Octets = Octets::of(expected);
            assert!(!octets.has_lowercase, "text={}", text);
        }
    }

    #[test]
    fn eq_ignore_octet_case_matches() {
        let test_cases: &[(&str, &str, bool)] = &[
            ("", "", true),
            ("abc", "abc", true),
            ("%2F", "%2f", true),
            ("%2f", "%2F", true),
            ("%C3%A9", "%c3%a9", true),
            ("%aB", "%Ab", true),
            ("a%2Fb", "a%2fb", true),
            // Only the hex digits of an octet are matched in either letter case.
            ("abc", "ABC", false),
            ("a%2Fb", "A%2Fb", false),
            ("%2Fa", "%2FA", false),
            ("%25af", "%25AF", false),
            // An octet is never decoded.
            ("%7E", "~", false),
            ("%41", "A", false),
            ("%2F", "%2E", false),
            // Text that is not valid never matches.
            ("%2F", "%2", false),
            ("%2F", "%zz", false),
            ("abc", "ab\u{e9}", false),
            ("%C3%A9", "\u{e9}", false),
        ];
        for (valid, text, expected) in test_cases {
            let result: bool = eq_ignore_octet_case(valid, text);
            assert_eq!(result, *expected, "valid={} text={}", valid, text);
        }
    }

    #[test]
    fn octets_uppercase_unreserved() {
        // The octet of an unreserved char is only decoded in a path, so it has a letter case too.
        let test_cases: &[(&str, &str)] = &[
            ("%7e", "%7E"),
            ("%7E", "%7E"),
            ("%6a%4A", "%6A%4A"),
            ("?%2d=%5f#%2e", "?%2D=%5F#%2E"),
        ];
        for (text, expected) in test_cases {
            let mut result: String = String::from(*text);
            make_octets_uppercase(result.as_mut_str());
            assert_eq!(result, *expected, "text={}", text);

            assert_eq!(has_lowercase_octet(text), text != expected, "text={}", text);
            assert!(!has_lowercase_octet(expected), "text={}", text);
        }
    }
}
