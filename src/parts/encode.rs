use alloc::string::String;
use enc::hex::HexEncoder;
use enc::percent::{PercentEncoder, SpecialSet};
use enc::{Encoder, StringEncoder};

/// The encoder for decoded text.
///
/// - Only the unreserved chars are left as they are.
/// - So the encoded text is valid in a path segment, a query param, or a fragment.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-2.3>
const ENCODER: PercentEncoder =
    PercentEncoder::new(HexEncoder::UPPER, SpecialSet::from_chars(b"-._~"));

/// Checks if the char `c` is unreserved, so it is never percent-encoded.
///
/// This is spelled out rather than asked of the encoder, so the check is not a call into `enc`.
pub(crate) const fn is_unreserved(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_' | b'~')
}

/// Gets the length of the percent-encoded `text`.
///
/// - A length that overflows is `usize::MAX`, which is over the limit of a URL on a 64-bit target.
/// - On any target it cannot be allocated, so a URL of that length is never built.
pub(crate) fn percent_encoded_len(text: &str) -> usize {
    ENCODER.encoded_len(text.as_bytes()).unwrap_or(usize::MAX)
}

/// Appends the percent-encoded `text` to the `out` string.
///
/// The encoded length must not overflow, which the caller checks with `percent_encoded_len`.
pub(crate) fn push_percent_encoded(out: &mut String, text: &str) {
    // The encoder only fails when the encoded length overflows.
    let result: Result<usize, enc::Error> = ENCODER.append_to_string(text.as_bytes(), out);
    debug_assert!(result.is_ok());
}

#[cfg(test)]
mod tests {
    use crate::parts::decode::{form_decode, percent_decode};
    use crate::parts::encode::{ENCODER, is_unreserved, percent_encoded_len, push_percent_encoded};
    use std::string::String;

    #[test]
    fn unreserved() {
        // Every char is checked so the set cannot drift from the chars the encoder leaves alone.
        for c in 0..=u8::MAX {
            assert_eq!(is_unreserved(c), !ENCODER.needs_encoding(c), "c={}", c);
        }
    }

    #[test]
    fn percent_encode() {
        let test_cases: &[(&str, &str)] = &[
            ("", ""),
            ("abc", "abc"),
            // The unreserved chars are left as they are.
            ("AZaz09-._~", "AZaz09-._~"),
            // A space is never a '+' char & a '+' char is always encoded.
            ("a b", "a%20b"),
            ("a+b", "a%2Bb"),
            // The chars that delimit the parts of a URL are encoded.
            ("a&b=c", "a%26b%3Dc"),
            ("/?#", "%2F%3F%23"),
            (":@[]", "%3A%40%5B%5D"),
            ("!$'()*,;", "%21%24%27%28%29%2A%2C%3B"),
            // The '%' char is encoded, so encoded text is encoded again.
            ("%", "%25"),
            ("%41", "%2541"),
            // Every octet of a multi-byte char is encoded.
            ("\u{e9}", "%C3%A9"),
            ("\u{4f60}", "%E4%BD%A0"),
            ("\u{1f600}", "%F0%9F%98%80"),
            ("\0\n\u{7f}", "%00%0A%7F"),
        ];
        for (text, expected) in test_cases {
            let mut result: String = String::from("?");
            push_percent_encoded(&mut result, text);
            assert_eq!(&result[1..], *expected, "text={:?}", text);

            // The length must match what is written exactly; it sizes the URL allocation.
            assert_eq!(percent_encoded_len(text), expected.len(), "text={:?}", text);

            // The encoded text has no '+' char, so both decoders get the text back.
            assert_eq!(
                percent_decode(expected).as_deref(),
                Ok(*text),
                "text={:?}",
                text
            );
            assert_eq!(
                form_decode(expected).as_deref(),
                Ok(*text),
                "text={:?}",
                text
            );
        }
    }
}
