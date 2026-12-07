use crate::Error;
use crate::Error::InvalidScheme;
use core::fmt::{Debug, Display, Formatter};

/// A web-based URL scheme.
///
/// - The `scheme` will not be empty.
/// - The `scheme` will be lowercase.
///
/// # Examples
/// ```
/// use web_url::Scheme;
///
/// let scheme: Scheme = Scheme::new("wss").unwrap();
/// assert_eq!(scheme.default_port(), Some(443));
/// assert_eq!(Scheme::HTTP.default_port(), Some(80));
/// assert!(Scheme::new("WSS").is_err());
/// ```
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-3.1>
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub struct Scheme<'a> {
    scheme: &'a str,
}

impl Scheme<'static> {
    //! Constants

    /// The `http` scheme.
    pub const HTTP: Self = Self { scheme: "http" };

    /// The `https` scheme.
    pub const HTTPS: Self = Self { scheme: "https" };
}

impl<'a> Scheme<'a> {
    //! Validation

    /// Checks if the `scheme` is valid.
    #[must_use]
    pub const fn is_valid(scheme: &str) -> bool {
        Self::is_valid_optionally_ignore_case(scheme, false)
    }

    /// Checks if the `scheme` is valid, ignoring case.
    ///
    /// A URL accepts a scheme in any case & makes it lowercase, so this is the check of a URL.
    #[must_use]
    pub const fn is_valid_ignore_case(scheme: &str) -> bool {
        Self::is_valid_optionally_ignore_case(scheme, true)
    }

    /// Checks if the `scheme` is valid, optionally ignoring case.
    const fn is_valid_optionally_ignore_case(scheme: &str, ignore_case: bool) -> bool {
        let bytes: &[u8] = scheme.as_bytes();
        if bytes.is_empty() || !Self::is_letter(bytes[0], ignore_case) {
            return false;
        }
        let mut index: usize = 1;
        while index < bytes.len() {
            if !Self::is_valid_char(bytes[index], ignore_case) {
                return false;
            }
            index += 1;
        }
        true
    }

    /// Checks if the char `c` is a letter, optionally ignoring case.
    const fn is_letter(c: u8, ignore_case: bool) -> bool {
        c.is_ascii_lowercase() || (ignore_case && c.is_ascii_uppercase())
    }

    /// Checks if the char `c` is valid after the first char, optionally ignoring case.
    const fn is_valid_char(c: u8, ignore_case: bool) -> bool {
        Self::is_letter(c, ignore_case) || c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.')
    }
}

impl<'a> Scheme<'a> {
    //! Construction

    /// Creates a new scheme.
    ///
    /// # Errors
    /// - [Error::InvalidScheme] if the `scheme` is not valid.
    pub const fn new(scheme: &'a str) -> Result<Self, Error> {
        if Self::is_valid(scheme) {
            Ok(Self { scheme })
        } else {
            Err(InvalidScheme)
        }
    }

    /// Creates a new scheme.
    ///
    /// # Safety
    /// The `scheme` must be valid.
    pub const unsafe fn new_unchecked(scheme: &'a str) -> Self {
        debug_assert!(Self::is_valid(scheme));

        Self { scheme }
    }
}

impl<'a> TryFrom<&'a str> for Scheme<'a> {
    type Error = Error;

    fn try_from(scheme: &'a str) -> Result<Self, Self::Error> {
        Self::new(scheme)
    }
}

impl<'a> Scheme<'a> {
    //! Properties

    /// Gets the scheme string.
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.scheme
    }
}

impl<'a> Scheme<'a> {
    //! Default Port

    /// Gets the default port of the scheme, or `None` if the scheme is not known.
    ///
    /// - The schemes with a default port in the WHATWG URL Standard are known.
    /// - More schemes may become known in a later version.
    ///
    /// # WHATWG
    /// <https://url.spec.whatwg.org/#special-scheme>
    #[must_use]
    pub const fn default_port(self) -> Option<u16> {
        match self.scheme.as_bytes() {
            b"http" | b"ws" => Some(80),
            b"https" | b"wss" => Some(443),
            b"ftp" => Some(21),
            _ => None,
        }
    }
}

impl<'a> Debug for Scheme<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Debug::fmt(self.scheme, f)
    }
}

impl<'a> Display for Scheme<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.pad(self.scheme)
    }
}

#[cfg(test)]
mod tests {
    use crate::Scheme;
    use std::format;

    #[test]
    fn is_valid() {
        // (scheme, expected, expected_ignore_case)
        let test_cases: &[(&str, bool, bool)] = &[
            ("", false, false),
            ("a", true, true),
            ("A", false, true),
            ("0", false, false),
            ("+", false, false),
            ("http", true, true),
            ("HTTP", false, true),
            ("Http", false, true),
            ("az09+-.", true, true),
            ("azAZ09+-.", false, true),
            // The '~', '_', ' ', '%', & non-ASCII chars are not scheme chars.
            ("a~", false, false),
            ("a_b", false, false),
            ("a b", false, false),
            ("a%20", false, false),
            ("a\u{4f60}", false, false),
            // The first char must be a letter, so the chars the rest accepts cannot lead.
            ("0abc", false, false),
            (".abc", false, false),
            ("-abc", false, false),
            // The ':' char ends the scheme & is not a scheme char.
            ("http:", false, false),
            ("http://example.com", false, false),
        ];

        for (scheme, expected, expected_ignore_case) in test_cases {
            let result: bool = Scheme::is_valid(scheme);
            assert_eq!(result, *expected, "scheme={}", scheme);

            let result: bool = Scheme::is_valid_ignore_case(scheme);
            assert_eq!(result, *expected_ignore_case, "scheme={}", scheme);
        }
    }

    #[test]
    fn default_port() {
        let test_cases: &[(&str, Option<u16>)] = &[
            ("http", Some(80)),
            ("https", Some(443)),
            ("ws", Some(80)),
            ("wss", Some(443)),
            ("ftp", Some(21)),
            // The `file` scheme is special in the WHATWG URL Standard but has no default port.
            ("file", None),
            // A scheme is matched whole, so a known scheme inside a longer one does not count.
            ("h", None),
            ("httpx", None),
            ("xhttp", None),
            ("http+unix", None),
            ("custom", None),
        ];

        for (scheme, expected) in test_cases {
            let result: Option<u16> = Scheme::new(scheme).unwrap().default_port();
            assert_eq!(result, *expected, "scheme={}", scheme);
        }
    }

    #[test]
    fn fmt() {
        // The display is padded like a string & the debug output is the quoted string.
        let value: Scheme = Scheme::new("https").unwrap();
        assert_eq!(format!("{}", value), "https");
        assert_eq!(format!("{:>7}", value), "  https");
        assert_eq!(format!("{:<7}|", value), "https  |");
        assert_eq!(format!("{:?}", value), "\"https\"");
    }
}
