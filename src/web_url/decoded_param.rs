use crate::web_url::WriteParam;
use crate::{WebUrl, percent_encoded_len, push_percent_encoded};
use alloc::string::String;

impl WebUrl {
    //! Decoded Query Param Mutation
    //!
    //! - The decoded `name` & `value` are percent-encoded as they are written to the URL.
    //! - Every char but the RFC 3986 unreserved chars is encoded, so a space is written as `%20`.
    //! - A param is matched by its decoded name, so the `%61` name is matched by the `a` name.

    /// Adds the query param with the decoded `name` & `value`.
    ///
    /// A query that is just a '?' is still one empty param, so the param follows a '&'.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn add_decoded_param(&mut self, name: &str, value: Option<&str>) {
        self.append_param(DecodedParam { name, value });
    }

    /// Adds the query param with the decoded `name` & `value`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_decoded_param(mut self, name: &str, value: Option<&str>) -> Self {
        self.add_decoded_param(name, value);
        self
    }

    /// Removes every query param with the decoded `name` & gets the number of removed params.
    ///
    /// - A param name that does not decode to valid UTF-8 is never the `name`.
    /// - Removing every param removes the query along with its '?'.
    pub fn remove_decoded_params(&mut self, name: &str) -> usize {
        self.rebuild_query(|param| param.is_decoded_name(name), None::<DecodedParam>)
    }

    /// Removes every query param with the decoded `name`.
    pub fn without_decoded_params(mut self, name: &str) -> Self {
        self.remove_decoded_params(name);
        self
    }

    /// Replaces every query param with the decoded `name` & gets the number of replaced params.
    ///
    /// - The first param with the name is replaced in its position & the rest are removed.
    /// - The param is appended as with `add_decoded_param` when no param has the name.
    /// - A param name that does not decode to valid UTF-8 is never the `name`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn replace_decoded_params(&mut self, name: &str, value: Option<&str>) -> usize {
        let param: DecodedParam = DecodedParam { name, value };
        let replaced: usize = self.rebuild_query(|other| other.is_decoded_name(name), Some(param));
        if replaced == 0 {
            self.append_param(param);
        }
        replaced
    }

    /// Replaces every query param with the decoded `name`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_replaced_decoded_params(mut self, name: &str, value: Option<&str>) -> Self {
        self.replace_decoded_params(name, value);
        self
    }
}

/// A query param with a decoded name & value, which are percent-encoded as they are written.
#[must_use]
#[derive(Copy, Clone, Debug)]
struct DecodedParam<'a> {
    name: &'a str,
    value: Option<&'a str>,
}

impl WriteParam for DecodedParam<'_> {
    // The encoder only writes uppercase hex digits.
    const MAY_WRITE_LOWERCASE: bool = false;

    fn written_len(self) -> usize {
        let name_len: usize = percent_encoded_len(self.name);
        let value_len: usize = self.value.map_or(0, percent_encoded_len);
        let separator_len: usize = self.value.is_some() as usize;
        name_len
            .saturating_add(value_len)
            .saturating_add(separator_len)
    }

    fn write(self, out: &mut String) {
        push_percent_encoded(out, self.name);
        if let Some(value) = self.value {
            out.push('=');
            push_percent_encoded(out, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{QueryParam, WebUrl};
    use std::str::FromStr;
    use std::string::String;

    #[test]
    fn add_decoded_param() {
        let test_cases: &[(&str, &str, Option<&str>, &str)] = &[
            ("https://host/p", "a", Some("1"), "https://host/p?a=1"),
            ("https://host/p#f", "a", Some("1"), "https://host/p?a=1#f"),
            ("https://host/p?", "a", Some("1"), "https://host/p?&a=1"),
            (
                "https://host/p?a=1",
                "a",
                Some("2"),
                "https://host/p?a=1&a=2",
            ),
            // A param with no value has no '=', which is distinct from an empty value.
            ("https://host/p", "flag", None, "https://host/p?flag"),
            ("https://host/p", "empty", Some(""), "https://host/p?empty="),
            ("https://host/p", "", None, "https://host/p?"),
            // A space is never written as a '+' char & a '+' char is always encoded.
            (
                "https://host/p?b=2",
                "q",
                Some("rust & cargo"),
                "https://host/p?b=2&q=rust%20%26%20cargo",
            ),
            (
                "https://host/p",
                "a b",
                Some("c+d"),
                "https://host/p?a%20b=c%2Bd",
            ),
            // The chars that would end the name, the value, or the query are encoded.
            (
                "https://host/p",
                "a=b",
                Some("c&d=e"),
                "https://host/p?a%3Db=c%26d%3De",
            ),
            (
                "https://host/p#f",
                "caf\u{e9}",
                Some("#/?"),
                "https://host/p?caf%C3%A9=%23%2F%3F#f",
            ),
            // The text is decoded text, so a '%' char is encoded rather than read as an octet.
            (
                "https://host/p",
                "%41",
                Some("100%"),
                "https://host/p?%2541=100%25",
            ),
        ];
        for (input, name, value, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            url.add_decoded_param(name, *value);
            assert_eq!(url.as_str(), *expected, "input={} name={}", input, name);

            // The added param is the last one & decodes back to the text.
            let param: QueryParam = url.query().unwrap().params().next_back().unwrap();
            assert_eq!(
                param.decoded_name().as_deref(),
                Ok(*name),
                "input={}",
                input
            );
            let decoded: Option<String> = param.decoded_value().unwrap().map(String::from);
            assert_eq!(decoded.as_deref(), *value, "input={} name={}", input, name);
        }
    }

    #[test]
    fn with_decoded_param() {
        let url: WebUrl = WebUrl::from_str("https://example.com/search")
            .unwrap()
            .with_decoded_param("q", Some("rust & cargo"))
            .with_decoded_param("exact", None);
        assert_eq!(
            url.as_str(),
            "https://example.com/search?q=rust%20%26%20cargo&exact"
        );
    }

    #[test]
    fn remove_decoded_params() {
        let test_cases: &[(&str, &str, usize, &str)] = &[
            ("https://host/p?a=1&b=2&a=3", "a", 2, "https://host/p?b=2"),
            ("https://host/p?a=1#f", "a", 1, "https://host/p#f"),
            // A param is matched by its decoded name, however the name is spelled.
            ("https://host/p?%61=1&a=2&b=3", "a", 2, "https://host/p?b=3"),
            (
                "https://host/p?a+b=1&a%20b=2&c=3",
                "a b",
                2,
                "https://host/p?c=3",
            ),
            (
                "https://host/p?a%2Bb=1&a+b=2",
                "a+b",
                1,
                "https://host/p?a+b=2",
            ),
            // The `name` is decoded text, so it does not match a name as it appears in the URL.
            (
                "https://host/p?a%20b=1",
                "a%20b",
                0,
                "https://host/p?a%20b=1",
            ),
            // A name that is not valid UTF-8 never matches & is left as it is.
            ("https://host/p?%FF=1&a=2", "a", 1, "https://host/p?%FF=1"),
            (
                "https://host/p?%FF=1",
                "\u{fffd}",
                0,
                "https://host/p?%FF=1",
            ),
            // A URL with no matching param is left untouched.
            ("https://host/p?a=1", "b", 0, "https://host/p?a=1"),
            ("https://host/p", "a", 0, "https://host/p"),
            // A query that is just a '?' is still one empty param.
            ("https://host/p?", "", 1, "https://host/p"),
        ];
        for (input, name, removed, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            let result: usize = url.remove_decoded_params(name);
            assert_eq!(result, *removed, "input={} name={}", input, name);
            assert_eq!(url.as_str(), *expected, "input={} name={}", input, name);
        }
    }

    #[test]
    fn without_decoded_params() {
        let url: WebUrl = WebUrl::from_str("https://host/p?a+b=1&c=2&a%20b=3")
            .unwrap()
            .without_decoded_params("a b");
        assert_eq!(url.as_str(), "https://host/p?c=2");
    }

    #[test]
    fn replace_decoded_params() {
        // The first param with the name is replaced in its position & the rest are removed.
        let test_cases: &[(&str, &str, Option<&str>, usize, &str)] = &[
            (
                "https://host/p?a=1",
                "a",
                Some("9"),
                1,
                "https://host/p?a=9",
            ),
            (
                "https://host/p?a=1#f",
                "a",
                Some("9"),
                1,
                "https://host/p?a=9#f",
            ),
            (
                "https://host/p?b=2&%61=1&c=3&a=4",
                "a",
                Some("x y"),
                2,
                "https://host/p?b=2&a=x%20y&c=3",
            ),
            // The replacement is always written in the one encoded form.
            (
                "https://host/p?a+b=1&c=2",
                "a b",
                Some("3"),
                1,
                "https://host/p?a%20b=3&c=2",
            ),
            // The replacement drops the value when it has none.
            ("https://host/p?a=1", "a", None, 1, "https://host/p?a"),
            // With no param of the name the param is appended, as with `add_decoded_param`.
            ("https://host/p", "a", Some("9"), 0, "https://host/p?a=9"),
            (
                "https://host/p?b=2#f",
                "a b",
                Some("&"),
                0,
                "https://host/p?b=2&a%20b=%26#f",
            ),
            (
                "https://host/p?%FF=1",
                "a",
                Some("2"),
                0,
                "https://host/p?%FF=1&a=2",
            ),
            // A query that is just a '?' is still one empty param.
            ("https://host/p?", "a", Some("9"), 0, "https://host/p?&a=9"),
            ("https://host/p?", "", Some("x"), 1, "https://host/p?=x"),
        ];
        for (input, name, value, replaced, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            let result: usize = url.replace_decoded_params(name, *value);
            assert_eq!(result, *replaced, "input={} name={}", input, name);
            assert_eq!(url.as_str(), *expected, "input={} name={}", input, name);
        }
    }

    #[test]
    fn with_replaced_decoded_params() {
        let url: WebUrl = WebUrl::from_str("https://host/p?a=1&b=2&%61=3")
            .unwrap()
            .with_replaced_decoded_params("a", Some("9"));
        assert_eq!(url.as_str(), "https://host/p?a=9&b=2");
    }
}
