use crate::Error::InvalidFragment;
use crate::{Error, parse, percent_decode};
use alloc::borrow::Cow;
use core::fmt::{Debug, Display, Formatter};

/// A web-based URL fragment.
///
/// - The `fragment` string will not be empty and will always start with a '#'.
/// - The `fragment` value (after the '#') may be empty.
/// - A fragment made with `new` is not normalized, so its octets may have lowercase hex digits.
///
/// # Examples
/// ```
/// use web_url::Fragment;
///
/// let fragment: Fragment = Fragment::new("#intro").unwrap();
/// assert_eq!(fragment.value(), "intro");
/// assert!(Fragment::new("intro").is_err());
/// ```
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-3.5>
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub struct Fragment<'a> {
    fragment: &'a str,
}

impl<'a> Fragment<'a> {
    //! Validation

    /// Checks if the `fragment` is valid.
    #[must_use]
    pub const fn is_valid(fragment: &str) -> bool {
        parse::is_valid_prefixed(fragment, b'#', "")
    }
}

impl<'a> Fragment<'a> {
    //! Construction

    /// Creates a new fragment.
    ///
    /// # Errors
    /// - [Error::InvalidFragment] if the `fragment` is not valid.
    pub const fn new(fragment: &'a str) -> Result<Self, Error> {
        if Self::is_valid(fragment) {
            Ok(Self { fragment })
        } else {
            Err(InvalidFragment)
        }
    }

    /// Creates a new fragment.
    ///
    /// # Safety
    /// The `fragment` must be valid.
    pub const unsafe fn new_unchecked(fragment: &'a str) -> Self {
        debug_assert!(Self::is_valid(fragment));

        Self { fragment }
    }
}

impl<'a> TryFrom<&'a str> for Fragment<'a> {
    type Error = Error;

    fn try_from(fragment: &'a str) -> Result<Self, Self::Error> {
        Self::new(fragment)
    }
}

impl<'a> Fragment<'a> {
    //! Properties

    /// Gets the fragment string. (will contain the '#' prefix)
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.fragment
    }

    /// Gets the fragment value. (will not contain the '#' prefix)
    #[must_use]
    pub const fn value(self) -> &'a str {
        self.fragment.split_at(1).1
    }
}

impl<'a> Fragment<'a> {
    //! Decoding
    //!
    //! A '+' char is not a space here, since the fragment is not form-encoded.

    /// Gets the decoded fragment value. (will not contain the '#' prefix)
    ///
    /// # Errors
    /// - [Error::InvalidUtf8] if the decoded value is not valid UTF-8.
    pub fn decoded_value(self) -> Result<Cow<'a, str>, Error> {
        percent_decode(self.value())
    }
}

impl<'a> Debug for Fragment<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Debug::fmt(self.fragment, f)
    }
}

impl<'a> Display for Fragment<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.pad(self.fragment)
    }
}

#[cfg(test)]
mod tests {
    use crate::Error::InvalidUtf8;
    use crate::{Error, Fragment};
    use std::borrow::Cow;
    use std::format;

    #[test]
    fn is_valid() {
        let test_cases: &[(&str, bool)] = &[
            ("", false),
            ("#", true),
            ("#azAZ09", true),
            ("#-._~!$&'()*+,;=:@/?", true),
            ("#!/&/=/~/", true),
            // A '%' char begins a percent-encoded octet & must be followed by two hex digits.
            ("#%20", true),
            ("#a%2Fb%2fc", true),
            ("#%00", true),
            ("#%aF", true),
            ("#%", false),
            ("#%2", false),
            ("#%zz", false),
            ("#%2g", false),
            ("#%%20", false),
            // The '#' char is not a fragment char, so only the prefix may be one.
            ("###", false),
            ("no-hash", false),
            ("# ", false),
            ("# x", false),
            ("#<>", false),
            ("#[]", false),
            ("#^`{|}\\\"", false),
            ("#\u{0}", false),
            ("#\u{4f60}", false),
        ];

        for (fragment, expected) in test_cases {
            let result: bool = Fragment::is_valid(fragment);
            assert_eq!(result, *expected, "fragment={}", fragment);
        }
    }

    #[test]
    fn value() {
        let test_cases: &[(&str, &str)] = &[("#", ""), ("#f%20g", "f%20g")];
        for (input, expected) in test_cases {
            let value: Fragment = Fragment::new(input).unwrap();
            assert_eq!(value.as_str(), *input, "input={}", input);
            assert_eq!(value.value(), *expected, "input={}", input);
        }
    }

    #[test]
    fn decoded_value() {
        let test_cases: &[(&str, Result<&str, Error>)] = &[
            ("#", Ok("")),
            ("#intro", Ok("intro")),
            // A '+' char is not a space, since the fragment is not form-encoded.
            ("#a%20b+c", Ok("a b+c")),
            ("#%2D-%2d", Ok("---")),
            ("#caf%C3%A9", Ok("caf\u{e9}")),
            ("#%ff", Err(InvalidUtf8)),
        ];
        for (input, expected) in test_cases {
            let fragment: Fragment = Fragment::new(input).unwrap();
            let expected: Result<Cow<str>, Error> = expected.map(Cow::Borrowed);
            assert_eq!(fragment.decoded_value(), expected, "input={}", input);
        }
    }

    #[test]
    fn fmt() {
        // The display is padded like a string & the debug output is the quoted string.
        let value: Fragment = Fragment::new("#f%20g").unwrap();
        assert_eq!(format!("{}", value), "#f%20g");
        assert_eq!(format!("{:>8}", value), "  #f%20g");
        assert_eq!(format!("{:<8}|", value), "#f%20g  |");
        assert_eq!(format!("{:?}", value), "\"#f%20g\"");
    }
}
