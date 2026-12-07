use crate::ParseError;
use crate::ParseError::InvalidUtf8;
use alloc::borrow::Cow;
use alloc::string::String;
use alloc::vec::Vec;
use enc::Decoder;
use enc::percent::PercentDecoder;

/// Decodes the percent-encoded `text`.
///
/// The `text` is borrowed when it has no percent-encoded octet.
///
/// # Errors
/// - [ParseError::InvalidUtf8] if the decoded text is not valid UTF-8.
pub(crate) fn percent_decode(text: &str) -> Result<Cow<'_, str>, ParseError> {
    if !text.contains('%') {
        return Ok(Cow::Borrowed(text));
    }

    let mut decoded: Vec<u8> = Vec::with_capacity(text.len());
    append_decoded(text, &mut decoded)?;
    to_text(decoded).map(Cow::Owned)
}

/// Decodes the form-encoded `text`, in which a '+' char is a space.
///
/// - The `text` is borrowed when it has no '+' char & no percent-encoded octet.
/// - Invalid UTF-8 is an error, rather than replaced with U+FFFD as the WHATWG decoder does.
///
/// # Errors
/// - [ParseError::InvalidUtf8] if the decoded text is not valid UTF-8.
///
/// # WHATWG
/// <https://url.spec.whatwg.org/#application/x-www-form-urlencoded>
pub(crate) fn form_decode(text: &str) -> Result<Cow<'_, str>, ParseError> {
    // Both chars are searched for in one pass, since most text has neither.
    if !text.bytes().any(|c| matches!(c, b'+' | b'%')) {
        return Ok(Cow::Borrowed(text));
    }

    // The text is split at the '+' chars before it is decoded, so a `%2B` octet stays a '+' char.
    let mut decoded: Vec<u8> = Vec::with_capacity(text.len());
    for (index, piece) in text.split('+').enumerate() {
        if index != 0 {
            decoded.push(b' ');
        }
        append_decoded(piece, &mut decoded)?;
    }
    to_text(decoded).map(Cow::Owned)
}

/// Appends the `text` to the `decoded` bytes with its percent-encoded octets decoded.
fn append_decoded(text: &str, decoded: &mut Vec<u8>) -> Result<(), ParseError> {
    // The decoder only fails when a length overflows, which text in memory cannot do.
    PercentDecoder::default()
        .append_to_vec(text.as_bytes(), decoded)
        .map(|_| ())
        .map_err(|_| InvalidUtf8)
}

/// Converts the `decoded` bytes to text.
fn to_text(decoded: Vec<u8>) -> Result<String, ParseError> {
    String::from_utf8(decoded).map_err(|_| InvalidUtf8)
}

#[cfg(test)]
mod tests {
    use crate::ParseError;
    use crate::ParseError::InvalidUtf8;
    use crate::parts::decode::{form_decode, percent_decode};
    use std::borrow::Cow;

    type TestCase<'a> = (&'a str, Result<&'a str, ParseError>);

    #[test]
    fn percent() {
        let test_cases: &[TestCase] = &[
            ("", Ok("")),
            ("abc", Ok("abc")),
            ("a%20b", Ok("a b")),
            ("%41%62", Ok("Ab")),
            ("%2f%2F", Ok("//")),
            ("%00", Ok("\0")),
            // The '%' char itself is decoded once.
            ("%25", Ok("%")),
            ("%2541", Ok("%41")),
            // A '+' char is only a space in form-encoded text.
            ("a+b", Ok("a+b")),
            ("%2B", Ok("+")),
            // The octets of a multi-byte char are decoded together.
            ("%C3%A9", Ok("\u{e9}")),
            ("%e4%bd%a0", Ok("\u{4f60}")),
            ("caf%C3%A9", Ok("caf\u{e9}")),
            // The decoded text must be valid UTF-8.
            ("%FF", Err(InvalidUtf8)),
            ("%C3", Err(InvalidUtf8)),
            ("a%E9b", Err(InvalidUtf8)),
        ];
        for (text, expected) in test_cases {
            let result: Result<Cow<str>, ParseError> = percent_decode(text);
            assert_eq!(result.as_deref(), expected.as_deref(), "text={}", text);

            // The text is only copied when there is something to decode.
            let borrowed: bool = matches!(result, Ok(Cow::Borrowed(_)));
            assert_eq!(borrowed, !text.contains('%'), "text={}", text);
        }
    }

    #[test]
    fn form() {
        let test_cases: &[TestCase] = &[
            ("", Ok("")),
            ("abc", Ok("abc")),
            ("a%20b", Ok("a b")),
            // A '+' char is a space, but a `%2B` octet is a '+' char.
            ("a+b", Ok("a b")),
            ("a%2Bb", Ok("a+b")),
            ("+%2B+", Ok(" + ")),
            ("a+b%20c", Ok("a b c")),
            ("a%2b+%41", Ok("a+ A")),
            ("++", Ok("  ")),
            ("+", Ok(" ")),
            ("+a", Ok(" a")),
            ("a+", Ok("a ")),
            ("caf%C3%A9+au+lait", Ok("caf\u{e9} au lait")),
            // An octet is decoded once, so a `%252B` octet is not a '+' char or a space.
            ("%252B", Ok("%2B")),
            // The decoded text must be valid UTF-8.
            ("+%FF", Err(InvalidUtf8)),
            ("%FF", Err(InvalidUtf8)),
        ];
        for (text, expected) in test_cases {
            let result: Result<Cow<str>, ParseError> = form_decode(text);
            assert_eq!(result.as_deref(), expected.as_deref(), "text={}", text);

            // The text is only copied when there is something to decode.
            let borrowed: bool = matches!(result, Ok(Cow::Borrowed(_)));
            let plain: bool = !text.contains('%') && !text.contains('+');
            assert_eq!(borrowed, plain, "text={}", text);
        }
    }
}
