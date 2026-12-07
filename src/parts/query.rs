use crate::Error::InvalidQuery;
use crate::{Error, parse};
use core::fmt::{Debug, Display, Formatter};

/// A web-based URL query.
///
/// - The `query` string will not be empty and will always start with a '?'.
/// - The `query` value (after the '?') may be empty.
/// - A query made with `new` is not normalized, so its octets may have lowercase hex digits.
///
/// # Examples
/// ```
/// use web_url::{Query, QueryParam};
///
/// let query: Query = Query::new("?a=1&b").unwrap();
/// assert_eq!(query.value(), "a=1&b");
///
/// let names: Vec<&str> = query.params().map(QueryParam::name).collect();
/// assert_eq!(names, ["a", "b"]);
/// ```
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-3.4>
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub struct Query<'a> {
    query: &'a str,
}

impl<'a> Query<'a> {
    //! Validation

    /// Checks if the `query` is valid.
    #[must_use]
    pub const fn is_valid(query: &str) -> bool {
        parse::is_valid_prefixed(query, b'?', "")
    }
}

impl<'a> Query<'a> {
    //! Construction

    /// Creates a new query.
    ///
    /// # Errors
    /// - [Error::InvalidQuery] if the `query` is not valid.
    pub const fn new(query: &'a str) -> Result<Self, Error> {
        if Self::is_valid(query) {
            Ok(Self { query })
        } else {
            Err(InvalidQuery)
        }
    }

    /// Creates a new query.
    ///
    /// # Safety
    /// The `query` must be valid.
    pub const unsafe fn new_unchecked(query: &'a str) -> Self {
        debug_assert!(Self::is_valid(query));

        Self { query }
    }
}

impl<'a> TryFrom<&'a str> for Query<'a> {
    type Error = Error;

    fn try_from(query: &'a str) -> Result<Self, Self::Error> {
        Self::new(query)
    }
}

impl<'a> Query<'a> {
    //! Properties

    /// Gets the query string. (will contain the '?' prefix)
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.query
    }

    /// Gets the query value. (will not contain the '?' prefix)
    #[must_use]
    pub const fn value(self) -> &'a str {
        self.query.split_at(1).1
    }
}

impl<'a> Debug for Query<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Debug::fmt(self.query, f)
    }
}

impl<'a> Display for Query<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.pad(self.query)
    }
}

#[cfg(test)]
mod tests {
    use crate::Query;
    use std::format;

    #[test]
    fn is_valid() {
        let test_cases: &[(&str, bool)] = &[
            ("", false),
            ("?", true),
            ("??", true),
            ("?azAZ09", true),
            ("?-._~!$&'()*+,;=:@/?", true),
            // A '%' char begins a percent-encoded octet & must be followed by two hex digits.
            ("?a=%20", true),
            ("?a=%26b", true),
            ("?%00", true),
            ("?%", false),
            ("?a=%2", false),
            ("?a=%zz", false),
            ("?a=%2g", false),
            // The '#' char ends the query & is not a query char.
            ("?#", false),
            ("no-question", false),
            ("? ", false),
            ("?<>", false),
            ("?[]", false),
            ("?^`{|}\\\"", false),
            ("?\u{0}", false),
            ("?\u{4f60}", false),
        ];

        for (query, expected) in test_cases {
            let result: bool = Query::is_valid(query);
            assert_eq!(result, *expected, "query={}", query);
        }
    }

    #[test]
    fn value() {
        let test_cases: &[(&str, &str)] = &[("?", ""), ("?a=1", "a=1")];
        for (input, expected) in test_cases {
            let value: Query = Query::new(input).unwrap();
            assert_eq!(value.as_str(), *input, "input={}", input);
            assert_eq!(value.value(), *expected, "input={}", input);
        }
    }

    #[test]
    fn fmt() {
        // The display is padded like a string & the debug output is the quoted string.
        let value: Query = Query::new("?a=1").unwrap();
        assert_eq!(format!("{}", value), "?a=1");
        assert_eq!(format!("{:>6}", value), "  ?a=1");
        assert_eq!(format!("{:<6}|", value), "?a=1  |");
        assert_eq!(format!("{:?}", value), "\"?a=1\"");
    }
}
