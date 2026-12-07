use crate::is_unreserved;
use crate::parse::has_lowercase_octet;
use enc::hex::HexDecoder;

/// The percent-encoded octets of valid text that are not in their normalized form.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2>
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub(crate) struct Octets {
    /// The number of octets of unreserved chars, which are normalized to the chars.
    pub(crate) unreserved: usize,

    /// Set when any other octet has a lowercase hex digit, which is normalized to uppercase.
    pub(crate) has_lowercase: bool,
}

impl Octets {
    //! Construction

    /// Gets the octets of the `text`, which must be valid.
    ///
    /// Most text has no octet, which is ruled out with a single search for the '%' char.
    pub(crate) fn of(text: &str) -> Self {
        let mut octets: Self = Self::default();
        if !text.contains('%') {
            return octets;
        }

        // The chars are read one at a time & an octet is read whole.
        let mut rest: &[u8] = text.as_bytes();
        while let [first, after @ ..] = rest {
            rest = after;
            if let (b'%', [high, low, after @ ..]) = (*first, after) {
                octets.add_octet(*high, *low);
                rest = after;
            }
        }
        octets
    }

    /// Gets the octets of the path of the `path_plus`, which is its first `path_len` chars.
    ///
    /// - A lowercase hex digit is also found in the query & fragment, where no octet is decoded.
    /// - Most URLs have no octet, which is ruled out with a single search for the '%' char.
    pub(crate) fn of_path_plus(path_plus: &str, path_len: usize) -> Self {
        if !path_plus.contains('%') {
            return Self::default();
        }

        let (path, after_path) = path_plus.split_at(path_len);
        let mut octets: Self = Self::of(path);
        octets.has_lowercase |= has_lowercase_octet(after_path);
        octets
    }
}

impl Octets {
    //! Mutation

    /// Adds the octet with the `high` & `low` hex digits.
    fn add_octet(&mut self, high: u8, low: u8) {
        if is_unreserved(HexDecoder::decode_bytes(high, low)) {
            self.unreserved += 1;
        } else if high.is_ascii_lowercase() || low.is_ascii_lowercase() {
            self.has_lowercase = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parse::Octets;
    use std::format;
    use std::string::String;

    #[test]
    fn of() {
        // The octets are `(unreserved, has_lowercase)`.
        let test_cases: &[(&str, (usize, bool))] = &[
            ("", (0, false)),
            ("abc", (0, false)),
            ("a%20b%2Fc", (0, false)),
            ("a%20b%2fc", (0, true)),
            ("%C3%a9", (0, true)),
            ("%7Euser/%41", (2, false)),
            // The octet of an unreserved char is decoded, so its letter case is not counted.
            ("%7euser", (1, false)),
            ("%7e%c3%A9", (1, true)),
            ("%2e%2E/%2f", (2, true)),
            ("%41%61%7a%2d", (4, false)),
            // A letter that is not a hex digit of an octet is not counted.
            ("abc%25def", (0, false)),
            ("%2541", (0, false)),
            ("%257e", (0, false)),
        ];
        for (text, expected) in test_cases {
            let octets: Octets = Octets::of(text);
            let result: (usize, bool) = (octets.unreserved, octets.has_lowercase);
            assert_eq!(result, *expected, "text={}", text);
        }
    }

    #[test]
    fn of_path_plus() {
        // The octets are `(unreserved, has_lowercase)`.
        let test_cases: &[(&str, &str, (usize, bool))] = &[
            ("/", "", (0, false)),
            ("/p", "?q#f", (0, false)),
            ("/a%2Fb", "?a=%2F#%2F", (0, false)),
            ("/%7Ea/%41", "?q", (2, false)),
            // A lowercase hex digit is found in any part.
            ("/a%2fb", "?a=%2F#%2F", (0, true)),
            ("/a%2Fb", "?a=%2f#%2F", (0, true)),
            ("/a%2Fb", "?a=%2F#%2f", (0, true)),
            ("/p", "#%c3%A9", (0, true)),
            // The octet of an unreserved char is only decoded in the path.
            ("/%7e", "", (1, false)),
            ("/%7e", "?%7E#%7E", (1, false)),
            ("/p", "?%7e", (0, true)),
            ("/p", "#%7e", (0, true)),
            ("/%7e", "?%7e", (1, true)),
            // Only the octets of the path are counted.
            ("/p", "?%7E%41#%2D", (0, false)),
        ];
        for (path, after_path, expected) in test_cases {
            let path_plus: String = format!("{}{}", path, after_path);
            let octets: Octets = Octets::of_path_plus(path_plus.as_str(), path.len());
            let result: (usize, bool) = (octets.unreserved, octets.has_lowercase);
            assert_eq!(result, *expected, "path_plus={}", path_plus);
        }
    }
}
