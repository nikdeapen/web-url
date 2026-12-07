use crate::{PieceIterator, Query, QueryParam};
use core::iter::FusedIterator;

impl<'a> Query<'a> {
    //! Params

    /// Gets the params.
    ///
    /// - A query that is just a '?' has one empty param.
    /// - A query that ends with a '&' has an empty last param.
    pub const fn params(self) -> QueryParams<'a> {
        QueryParams {
            pieces: PieceIterator::new(self.value(), b'&'),
        }
    }

    /// Gets the first param with the `name`.
    ///
    /// - The `name` is matched as it appears in the query, so it is not decoded.
    /// - The hex digits of a percent-encoded octet match in either letter case.
    #[must_use]
    pub fn param(self, name: &str) -> Option<QueryParam<'a>> {
        self.params().find(|param| param.is_name(name))
    }

    /// Gets the first param with the decoded `name`.
    ///
    /// - Each name is form-decoded before it is compared, so a '+' char is a space.
    /// - A param never matches when its name does not decode to valid UTF-8.
    /// - The returned param is not decoded.
    #[must_use]
    pub fn decoded_param(self, name: &str) -> Option<QueryParam<'a>> {
        self.params().find(|param| param.is_decoded_name(name))
    }
}

impl<'a> IntoIterator for Query<'a> {
    type Item = QueryParam<'a>;
    type IntoIter = QueryParams<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.params()
    }
}

/// An iterator over the params of a query.
#[must_use]
#[derive(Clone, Debug)]
pub struct QueryParams<'a> {
    pieces: PieceIterator<'a>,
}

impl<'a> Iterator for QueryParams<'a> {
    type Item = QueryParam<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        // A valid query split at its '&' chars is valid params, since an octet never has a '&'.
        self.pieces
            .next()
            .map(|param| unsafe { QueryParam::new_unchecked(param) })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.pieces.size_hint()
    }
}

impl<'a> DoubleEndedIterator for QueryParams<'a> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        // A valid query split at its '&' chars is valid params, since an octet never has a '&'.
        self.pieces
            .next_back()
            .map(|param| unsafe { QueryParam::new_unchecked(param) })
    }
}

impl<'a> FusedIterator for QueryParams<'a> {}

#[cfg(test)]
mod tests {
    use crate::Query;
    use std::vec::Vec;

    /// `(name, value)`
    type ParamParts<'a> = (&'a str, Option<&'a str>);

    #[test]
    fn params() {
        let test_cases: &[(&str, &[ParamParts])] = &[
            ("?", &[("", None)]),
            ("?&", &[("", None), ("", None)]),
            ("?a", &[("a", None)]),
            ("?a=", &[("a", Some(""))]),
            ("?=", &[("", Some(""))]),
            ("?a&", &[("a", None), ("", None)]),
            (
                "?the&query=params",
                &[("the", None), ("query", Some("params"))],
            ),
            (
                "?a=1&b=2&a=3",
                &[("a", Some("1")), ("b", Some("2")), ("a", Some("3"))],
            ),
        ];

        for (query, expected) in test_cases {
            let query: Query = Query::new(query).unwrap();
            let result: Vec<ParamParts> = query.params().map(|p| (p.name(), p.value())).collect();
            assert_eq!(result.as_slice(), *expected, "query={}", query);
        }
    }

    #[test]
    fn param() {
        // The first param with the name is found. The name is compared as it appears in the query.
        let test_cases: &[(&str, &str, Option<ParamParts>)] = &[
            ("?a=1&b=2&a=3", "a", Some(("a", Some("1")))),
            ("?a=1&b=2&a=3", "b", Some(("b", Some("2")))),
            ("?flag", "flag", Some(("flag", None))),
            ("?a=1", "b", None),
            // A query that is just a '?' is still one empty param.
            ("?", "", Some(("", None))),
            ("?a%20b=1", "a b", None),
            ("?a%20b=1", "a%20b", Some(("a%20b", Some("1")))),
            // The hex digits of an octet match in either letter case.
            ("?a%2Fb=1", "a%2fb", Some(("a%2Fb", Some("1")))),
            ("?a%2fb=1", "a%2Fb", Some(("a%2fb", Some("1")))),
            ("?%c3%A9=1&%C3%A9=2", "%C3%a9", Some(("%c3%A9", Some("1")))),
            // The other letters do not, & an octet is never decoded.
            ("?A%2Fb=1", "a%2Fb", None),
            ("?%7E=1", "~", None),
            ("?~=1", "%7E", None),
        ];

        for (query, name, expected) in test_cases {
            let query: Query = Query::new(query).unwrap();
            let result: Option<ParamParts> = query.param(name).map(|p| (p.name(), p.value()));
            assert_eq!(result, *expected, "query={} name={}", query, name);
        }
    }

    #[test]
    fn decoded_param() {
        // The first param with the decoded name is found. The param is returned as it appears.
        let test_cases: &[(&str, &str, Option<ParamParts>)] = &[
            ("?a=1&b=2&a=3", "a", Some(("a", Some("1")))),
            ("?a%20b=1", "a b", Some(("a%20b", Some("1")))),
            ("?a+b=1", "a b", Some(("a+b", Some("1")))),
            ("?a%2Bb=1", "a+b", Some(("a%2Bb", Some("1")))),
            ("?%61=1&a=2", "a", Some(("%61", Some("1")))),
            ("?flag", "flag", Some(("flag", None))),
            ("?a=1", "b", None),
            // The decoded name is compared, so the name as it appears does not match.
            ("?a%20b=1", "a%20b", None),
            // A query that is just a '?' is still one empty param.
            ("?", "", Some(("", None))),
            // A name that is not valid UTF-8 never matches.
            ("?%FF=1&a=2", "a", Some(("a", Some("2")))),
            ("?%FF=1", "\u{fffd}", None),
        ];

        for (query, name, expected) in test_cases {
            let query: Query = Query::new(query).unwrap();
            let result: Option<ParamParts> =
                query.decoded_param(name).map(|p| (p.name(), p.value()));
            assert_eq!(result, *expected, "query={} name={}", query, name);
        }
    }

    #[test]
    fn rev() {
        let test_cases: &[(&str, &[ParamParts])] = &[
            ("?", &[("", None)]),
            ("?a&", &[("", None), ("a", None)]),
            (
                "?a=1&b&c=",
                &[("c", Some("")), ("b", None), ("a", Some("1"))],
            ),
        ];
        for (query, expected) in test_cases {
            let query: Query = Query::new(query).unwrap();
            let result: Vec<ParamParts> = query
                .params()
                .rev()
                .map(|p| (p.name(), p.value()))
                .collect();
            assert_eq!(result.as_slice(), *expected, "query={}", query);
        }
    }
}
