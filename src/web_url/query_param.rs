use crate::web_url::WriteParam;
use crate::{Query, QueryParam, QueryParams, WebUrl, parse};

impl WebUrl {
    //! Query Param Mutation
    //!
    //! - The hex digits of the percent-encoded octets of a written param are made uppercase.
    //! - A name is matched as it appears, with those hex digits matching in either letter case.

    /// Adds the query `param`.
    ///
    /// - A query that is just a '?' is still one empty param, so the `param` follows a '&'.
    /// - The hex digits of the percent-encoded octets of the `param` are made uppercase.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn add_param(&mut self, param: QueryParam) {
        self.append_param(param);
    }

    /// Adds the query `param`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_param(mut self, param: QueryParam) -> Self {
        self.add_param(param);
        self
    }

    /// Removes every query param with the `name` & gets the number of removed params.
    ///
    /// - Removing every param removes the query along with its '?'.
    /// - The hex digits of a percent-encoded octet in the `name` match in either letter case.
    pub fn remove_params(&mut self, name: &str) -> usize {
        self.rebuild_query(|param| param.is_name(name), None::<QueryParam>)
    }

    /// Removes every query param with the `name`.
    pub fn without_params(mut self, name: &str) -> Self {
        self.remove_params(name);
        self
    }

    /// Replaces every query param named like the `param` & gets the number of replaced params.
    ///
    /// - The first param with the name keeps its position & the rest are removed.
    /// - When no param has the name the `param` is appended as with `add_param`.
    /// - The hex digits of a percent-encoded octet in the name match in either letter case.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn replace_params(&mut self, param: QueryParam) -> usize {
        let name: &str = param.name();
        let replaced: usize = self.rebuild_query(|other| other.is_name(name), Some(param));
        if replaced == 0 {
            self.add_param(param);
        }
        replaced
    }

    /// Replaces every query param named like the `param`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_replaced_params(mut self, param: QueryParam) -> Self {
        self.replace_params(param);
        self
    }
}

impl WebUrl {
    //! Query Param Writing
    //!
    //! A written param is either a [QueryParam] or decoded text that is encoded as it is written.

    /// Appends the `param` to the query.
    ///
    /// A query that is just a '?' is still one empty param, so the `param` is appended after a '&'.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub(in crate::web_url) fn append_param<P: WriteParam>(&mut self, param: P) {
        let separator: char = if self.offsets.path_end == self.offsets.query_end {
            '?'
        } else {
            '&'
        };

        let added: usize = Self::push_param_len(param);
        Self::check_len(self.url.len().saturating_add(added));
        let at: usize = self.offsets.query_end as usize;
        if at == self.url.len() {
            // The URL has no fragment, so the param is appended in place without building a copy.
            self.url.reserve(added);
            Self::push_param(&mut self.url, separator, param);
        } else {
            let mut insert: String = String::with_capacity(added);
            Self::push_param(&mut insert, separator, param);
            self.url.insert_str(at, insert.as_str());
        }
        self.offsets.query_end = (at + added) as u32;

        if P::MAY_WRITE_LOWERCASE {
            parse::make_octets_uppercase(&mut self.url[at..at + added]);
        }

        debug_assert!(self.is_consistent());
    }

    /// Removes every query param that `is_match`, putting the `replacement` in place of the first.
    ///
    /// - The number of matched params is returned.
    /// - The query is left untouched when no param matches.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub(in crate::web_url) fn rebuild_query<M, P>(
        &mut self,
        is_match: M,
        replacement: Option<P>,
    ) -> usize
    where
        M: Fn(QueryParam) -> bool,
        P: WriteParam,
    {
        let Some(query) = self.query() else {
            return 0;
        };
        let mut params: QueryParams = query.params();
        let Some(kept_len) = Self::skip_to_param(&mut params, &is_match) else {
            return 0;
        };

        // The query is rebuilt in one pass, starting only once a param matches.
        let mut rebuilt: String = Self::start_rebuilt_query(query, kept_len, replacement);
        let matched: usize = 1 + Self::push_params_without(&mut rebuilt, params, &is_match);
        self.set_query_str(rebuilt.as_str());
        matched
    }

    /// Advances the `params` past the first param that `is_match` & gets the length before it.
    ///
    /// Each param before it spans `push_param_len` bytes, counting its '?' or '&' separator.
    /// The length is `None` when no param matches.
    fn skip_to_param<M>(params: &mut QueryParams, is_match: M) -> Option<usize>
    where
        M: Fn(QueryParam) -> bool,
    {
        let mut len: usize = 0;
        for param in params {
            if is_match(param) {
                return Some(len);
            }
            len += Self::push_param_len(param);
        }
        None
    }

    /// Starts the rebuilt query with the first `kept_len` bytes of the `query` & the `replacement`.
    ///
    /// The params before the first match are unchanged, so they are copied whole.
    /// The `replacement` is the only new text, so it alone has its octets made uppercase.
    /// The capacity fits the rest of the `query` too, so the string never grows.
    ///
    /// # Panics
    /// Panics if the `replacement` alone would exceed `WebUrl::MAX_LEN`.
    fn start_rebuilt_query<P: WriteParam>(
        query: Query,
        kept_len: usize,
        replacement: Option<P>,
    ) -> String {
        // The replacement is checked before the query is allocated, since its length is unbounded.
        let replacement_len: usize = replacement.map_or(0, Self::push_param_len);
        Self::check_len(replacement_len);

        let max_len: usize = query.as_str().len().saturating_add(replacement_len);
        let mut rebuilt: String = String::with_capacity(max_len);
        rebuilt.push_str(&query.as_str()[..kept_len]);
        if let Some(replacement) = replacement {
            Self::push_query_param(&mut rebuilt, replacement);
            if P::MAY_WRITE_LOWERCASE {
                parse::make_octets_uppercase(&mut rebuilt[kept_len..]);
            }
        }
        rebuilt
    }

    /// Appends the `params` that are not an `is_match` to the `query` & gets the number that are.
    fn push_params_without<M>(query: &mut String, params: QueryParams, is_match: M) -> usize
    where
        M: Fn(QueryParam) -> bool,
    {
        let mut matched: usize = 0;
        for param in params {
            if is_match(param) {
                matched += 1;
            } else {
                Self::push_query_param(query, param);
            }
        }
        matched
    }

    /// Appends the `separator` & the `param` to the `out` string.
    ///
    /// This is the only place a param is spelled out, so `push_param_len` must match what it
    /// writes.
    fn push_param<P: WriteParam>(out: &mut String, separator: char, param: P) {
        out.push(separator);
        param.write(out);
    }

    /// Gets the number of bytes `push_param` appends for the `param`. (including its separator)
    ///
    /// A length that overflows is `usize::MAX`, which is over the length limit of any URL.
    fn push_param_len<P: WriteParam>(param: P) -> usize {
        param.written_len().saturating_add(1)
    }

    /// Appends the `param` to the `query` string being rebuilt, with its separator.
    ///
    /// The '?' separator is used when the `query` is empty, otherwise the '&' separator is used.
    fn push_query_param<P: WriteParam>(query: &mut String, param: P) {
        Self::push_param(query, if query.is_empty() { '?' } else { '&' }, param);
    }
}

#[cfg(test)]
mod tests {
    use crate::{QueryParam, WebUrl};
    use std::str::FromStr;

    #[test]
    fn add_param() {
        // Exactly one param is appended & the existing params are untouched. The '?' separator
        // starts a query & the '&' separator follows any existing param, even the empty one of a
        // query that is just a '?'.
        let test_cases: &[(&str, &str, &str)] = &[
            ("https://host/p", "a=1", "https://host/p?a=1"),
            ("https://host/p#f", "a=1", "https://host/p?a=1#f"),
            ("https://host/p?", "a=1", "https://host/p?&a=1"),
            ("https://host/p?#f", "a=1", "https://host/p?&a=1#f"),
            ("https://host/p?&", "a=1", "https://host/p?&&a=1"),
            ("https://host/p?b=2", "a=1", "https://host/p?b=2&a=1"),
            ("https://host/p?b=2&", "a=1", "https://host/p?b=2&&a=1"),
            ("https://host/p?b=2#f", "a=1", "https://host/p?b=2&a=1#f"),
            ("https://host/p?a=1", "a=2", "https://host/p?a=1&a=2"),
            // A param with no value has no '=', which is distinct from an empty value.
            ("https://host/p", "flag", "https://host/p?flag"),
            (
                "https://host/p?flag",
                "empty=",
                "https://host/p?flag&empty=",
            ),
            // The hex digits of an octet are made uppercase & no octet is decoded.
            ("https://host/p", "%7e=%2f", "https://host/p?%7E=%2F"),
            (
                "https://host/p?b=2#%2F",
                "a=%c3%a9",
                "https://host/p?b=2&a=%C3%A9#%2F",
            ),
            ("https://host/p", "a=%25af", "https://host/p?a=%25af"),
        ];
        for (input, param, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            url.add_param(QueryParam::try_from(*param).unwrap());
            assert_eq!(url.as_str(), *expected, "input={} param={}", input, param);
        }
    }

    #[test]
    fn with_param() {
        let url: WebUrl = WebUrl::from_str("https://example.com")
            .unwrap()
            .with_param(QueryParam::try_from("a=1").unwrap())
            .with_param(QueryParam::try_from("b=2").unwrap());
        assert_eq!(url.as_str(), "https://example.com/?a=1&b=2");
    }

    #[test]
    fn remove_params() {
        // Removing every param removes the query along with its '?'.
        let test_cases: &[(&str, &str, usize, &str)] = &[
            ("https://host/p?a=1", "a", 1, "https://host/p"),
            ("https://host/p?a=1&b=2", "a", 1, "https://host/p?b=2"),
            ("https://host/p?a=1&b=2&a=3", "a", 2, "https://host/p?b=2"),
            (
                "https://host/p?b=2&c=3&a=1&d=4&a=5",
                "a",
                2,
                "https://host/p?b=2&c=3&d=4",
            ),
            ("https://host/p?a&a=", "a", 2, "https://host/p"),
            ("https://host/p?a=1&b=2#f", "a", 1, "https://host/p?b=2#f"),
            ("https://host/p?a=1#f", "a", 1, "https://host/p#f"),
            // A URL with no matching param is left untouched.
            ("https://host/p?a=1", "b", 0, "https://host/p?a=1"),
            ("https://host/p", "a", 0, "https://host/p"),
            // A query that is just a '?' is still one empty param.
            ("https://host/p?", "", 1, "https://host/p"),
            ("https://host/p?&", "", 2, "https://host/p"),
            ("https://host/p?&a=1", "", 1, "https://host/p?a=1"),
            // The hex digits of an octet in the name match in either letter case.
            (
                "https://host/p?%c3%a9=1&b=2",
                "%c3%a9",
                1,
                "https://host/p?b=2",
            ),
            (
                "https://host/p?%C3%A9=1&b=2",
                "%c3%A9",
                1,
                "https://host/p?b=2",
            ),
            // The other letters do not, & an octet is never decoded.
            ("https://host/p?A=1", "a", 0, "https://host/p?A=1"),
            ("https://host/p?%7E=1", "~", 0, "https://host/p?%7E=1"),
            ("https://host/p?~=1", "%7E", 0, "https://host/p?~=1"),
        ];
        for (input, name, removed, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            assert_eq!(
                url.remove_params(name),
                *removed,
                "input={} name={}",
                input,
                name
            );
            assert_eq!(url.as_str(), *expected, "input={} name={}", input, name);
        }
    }

    #[test]
    fn without_params() {
        let url: WebUrl = WebUrl::from_str("https://host/p?a=1&b=2&a=3")
            .unwrap()
            .without_params("a");
        assert_eq!(url.as_str(), "https://host/p?b=2");
    }

    #[test]
    fn replace_params() {
        // The first param with the name keeps its position & the rest are removed.
        let test_cases: &[(&str, &str, usize, &str)] = &[
            ("https://host/p?a=1", "a=9", 1, "https://host/p?a=9"),
            ("https://host/p?b=2&a=1", "a=9", 1, "https://host/p?b=2&a=9"),
            (
                "https://host/p?b=2&c=3&a=1&d=4&a=5",
                "a=9",
                2,
                "https://host/p?b=2&c=3&a=9&d=4",
            ),
            (
                "https://host/p?a=1&b=2&a=3",
                "a=9",
                2,
                "https://host/p?a=9&b=2",
            ),
            ("https://host/p?a=1#f", "a=9", 1, "https://host/p?a=9#f"),
            // The replacement drops the value when it has none.
            ("https://host/p?a=1", "a", 1, "https://host/p?a"),
            // With no param of the name the replacement is appended, as with `add_param`.
            ("https://host/p", "a=9", 0, "https://host/p?a=9"),
            ("https://host/p?b=2", "a=9", 0, "https://host/p?b=2&a=9"),
            ("https://host/p#f", "a=9", 0, "https://host/p?a=9#f"),
            // A query that is just a '?' is still one empty param.
            ("https://host/p?", "a=9", 0, "https://host/p?&a=9"),
            ("https://host/p?", "", 1, "https://host/p?"),
            // The hex digits of an octet are made uppercase & no octet is decoded.
            (
                "https://host/p?a=1&b=2",
                "a=%2f%7e",
                1,
                "https://host/p?a=%2F%7E&b=2",
            ),
            (
                "https://host/p?b=2",
                "a=%2f%7e",
                0,
                "https://host/p?b=2&a=%2F%7E",
            ),
            // The hex digits of an octet in the name match in either letter case.
            ("https://host/p?%2F=1", "%2F=9", 1, "https://host/p?%2F=9"),
            ("https://host/p?%2F=1", "%2f=9", 1, "https://host/p?%2F=9"),
            (
                "https://host/p?a=1&%c3%a9=2",
                "%C3%a9",
                1,
                "https://host/p?a=1&%C3%A9",
            ),
            // The other letters do not, & an octet is never decoded.
            (
                "https://host/p?A%2F=1",
                "a%2F=9",
                0,
                "https://host/p?A%2F=1&a%2F=9",
            ),
            ("https://host/p?%7E=1", "~=9", 0, "https://host/p?%7E=1&~=9"),
        ];
        for (input, param, replaced, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            let param: QueryParam = QueryParam::try_from(*param).unwrap();
            assert_eq!(
                url.replace_params(param),
                *replaced,
                "input={} param={}",
                input,
                param
            );
            assert_eq!(url.as_str(), *expected, "input={} param={}", input, param);
        }
    }

    #[test]
    fn replace_params_twice() {
        // The written name has uppercase hex digits, which the same param must still match.
        let param: QueryParam = QueryParam::try_from("caf%c3%a9=1").unwrap();
        let mut url: WebUrl = WebUrl::from_str("https://host/p").unwrap();
        assert_eq!(url.replace_params(param), 0);
        assert_eq!(url.replace_params(param), 1);
        assert_eq!(url.as_str(), "https://host/p?caf%C3%A9=1");

        let found: Option<QueryParam> = url.query().unwrap().param(param.name());
        assert_eq!(found.map(QueryParam::value), Some(Some("1")));
    }

    #[test]
    fn with_replaced_params() {
        let url: WebUrl = WebUrl::from_str("https://host/p?a=1&b=2&a=3")
            .unwrap()
            .with_replaced_params(QueryParam::try_from("a=9").unwrap());
        assert_eq!(url.as_str(), "https://host/p?a=9&b=2");
    }
}
