use crate::is_unreserved;
use enc::hex::HexDecoder;

/// Gets the length of the `text` with the octets of its unreserved chars decoded.
///
/// A decoded octet is two chars shorter.
pub(crate) fn decoded_unreserved_len(text: &str) -> usize {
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
/// Any other octet is written as it is, so its hex digits keep their letter case.
///
/// # RFC 3986
/// The octet of an unreserved char is equivalent to the char & is normalized to it.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.2>
pub(crate) fn write_decoded_unreserved(text: &str, out: &mut String) {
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

/// Makes the hex digits of the percent-encoded octets of the `text` uppercase.
///
/// # RFC 3986
/// The hex digits are equivalent in either letter case & are normalized to uppercase.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2.1>
pub(crate) fn make_octets_uppercase(text: &mut str) {
    let mut start: usize = 0;
    while let Some(at) = find_octet(&text[start..]) {
        let end: usize = (start + at + 3).min(text.len());
        text[start + at..end].make_ascii_uppercase();
        start = end;
    }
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
        Octets, decoded_unreserved_len, make_octets_uppercase, write_decoded_unreserved,
    };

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
        ];
        for (text, expected) in test_cases {
            let mut result: String = String::from(*text);
            make_octets_uppercase(result.as_mut_str());
            assert_eq!(result, *expected, "text={}", text);

            // A lowercase hex digit is found exactly when there is one to change.
            let octets: Octets = Octets::of(text);
            assert_eq!(octets.has_lowercase, text != expected, "text={}", text);
            let octets: Octets = Octets::of(expected);
            assert!(!octets.has_lowercase, "text={}", text);
        }
    }
}
