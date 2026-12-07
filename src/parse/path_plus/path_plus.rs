use crate::ParseError;
use crate::parse::{
    Octets, canonical_path_len, check_fragment, has_lowercase_octet, parse_path, parse_query,
};

/// The parsing data for a web-based URL from the path to the end.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) struct PathPlus {
    /// The length of the path including the '/'. (will be 1+)
    pub(crate) path_len: usize,

    /// The length of the canonical path. (will be 1+)
    pub(crate) canonical_path_len: usize,

    /// Set when an octet has a lowercase hex digit that must be made uppercase.
    ///
    /// - An octet of the path counts unless it is the octet of an unreserved char.
    /// - An octet in a segment that a '..' removes may still count, which only costs a no-op pass.
    /// - Every octet of the query & fragment counts, since none of them is decoded.
    pub(crate) has_lowercase_octet: bool,

    /// The length of the query including the '?'. (will be 0+)
    pub(crate) query_len: usize,
}

impl PathPlus {
    //! Construction

    /// Parses the `path_plus`. (the path, the optional query, & the optional fragment)
    ///
    /// The path, query, & fragment will be validated.
    pub(crate) fn parse(path_plus: &str) -> Result<Self, ParseError> {
        let (path, query_plus) = parse_path(path_plus)?;
        let path: &str = path.as_str();
        let octets: Octets = Octets::of_path_plus(path_plus, path.len());

        Ok(Self {
            path_len: path.len(),
            canonical_path_len: canonical_path_len(path, octets),
            has_lowercase_octet: octets.has_lowercase,
            query_len: parse_query_len(query_plus)?,
        })
    }

    /// Parses the `query_plus`. (the optional query & the optional fragment)
    ///
    /// - This is used when the URL has no explicit path, so the path is implied to be a '/'.
    /// - The implied '/' is counted in the `path_len`, though the `query_plus` doesn't have it.
    /// - The query & fragment will be validated.
    pub(crate) fn parse_query_plus(query_plus: &str) -> Result<Self, ParseError> {
        let query_len: usize = parse_query_len(query_plus)?;

        // The implied path is a single '/' which is already canonical.
        Ok(Self {
            path_len: 1,
            canonical_path_len: 1,
            has_lowercase_octet: has_lowercase_octet(query_plus),
            query_len,
        })
    }
}

/// Validates the query & fragment of the `query_plus` & gets the length of the query.
///
/// The length includes the '?' char & is zero when there is no query.
fn parse_query_len(query_plus: &str) -> Result<usize, ParseError> {
    let (query, after_query) = parse_query(query_plus)?;
    check_fragment(after_query)?;

    Ok(query.map(|q| q.as_str().len()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use crate::ParseError;
    use crate::ParseError::{InvalidFragment, InvalidPath, InvalidQuery};
    use crate::parse::PathPlus;

    /// Creates the expected path-plus. (for a canonical path & uppercase octets)
    fn lens(path_len: usize, query_len: usize) -> PathPlus {
        PathPlus {
            path_len,
            canonical_path_len: path_len,
            has_lowercase_octet: false,
            query_len,
        }
    }

    /// Creates the expected path-plus with a lowercase octet. (for a canonical path)
    fn lowercase(path_len: usize, query_len: usize) -> PathPlus {
        PathPlus {
            has_lowercase_octet: true,
            ..lens(path_len, query_len)
        }
    }

    #[test]
    fn path_plus() {
        let test_cases: &[(&str, Result<PathPlus, ParseError>)] = &[
            ("/", Ok(lens(1, 0))),
            ("/p", Ok(lens(2, 0))),
            ("/p?a=1", Ok(lens(2, 4))),
            ("/p#frag", Ok(lens(2, 0))),
            ("/p?a=1#frag", Ok(lens(2, 4))),
            // A lowercase hex digit is found in any part.
            ("/%2F?%2F#%2F", Ok(lens(4, 4))),
            ("/%2f?%2F#%2F", Ok(lowercase(4, 4))),
            ("/%2F?%2f#%2F", Ok(lowercase(4, 4))),
            ("/%2F?%2F#%2f", Ok(lowercase(4, 4))),
            ("/p?%7e", Ok(lowercase(2, 4))),
            ("/p#%7e", Ok(lowercase(2, 0))),
            ("", Err(InvalidPath)),
            ("no-slash", Err(InvalidPath)),
            ("/p q", Err(InvalidPath)),
            ("/p?a b", Err(InvalidQuery)),
            ("/p#a b", Err(InvalidFragment)),
        ];
        for (input, expected) in test_cases {
            let result: Result<PathPlus, ParseError> = PathPlus::parse(input);
            assert_eq!(result, *expected, "input={}", input);
        }
    }

    #[test]
    fn query_plus() {
        let test_cases: &[(&str, Result<PathPlus, ParseError>)] = &[
            ("", Ok(lens(1, 0))),
            ("?", Ok(lens(1, 1))),
            ("?a=1", Ok(lens(1, 4))),
            ("#", Ok(lens(1, 0))),
            ("#frag", Ok(lens(1, 0))),
            ("?a=1#frag", Ok(lens(1, 4))),
            // A lowercase hex digit is found in either part.
            ("?%2F#%2F", Ok(lens(1, 4))),
            ("?%2f#%2F", Ok(lowercase(1, 4))),
            ("?%2F#%2f", Ok(lowercase(1, 4))),
            ("#%7e", Ok(lowercase(1, 0))),
            ("?a b", Err(InvalidQuery)),
            ("#a b", Err(InvalidFragment)),
            ("not-a-query", Err(InvalidFragment)),
        ];
        for (input, expected) in test_cases {
            let result: Result<PathPlus, ParseError> = PathPlus::parse_query_plus(input);
            assert_eq!(result, *expected, "input={}", input);
        }
    }
}
