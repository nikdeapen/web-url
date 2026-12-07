use crate::{ParseError, WebUrl};
use alloc::string::String;

impl WebUrl {
    //! Reference Resolution

    /// Resolves the `reference` against this URL, which is the base URL.
    ///
    /// The `reference` is a URL or a relative reference, which keeps the start of this URL:
    /// - A `reference` with a scheme is a URL on its own & keeps nothing.
    /// - A `reference` that starts with `//` keeps the scheme.
    /// - A `reference` that starts with a '/' also keeps the host & port.
    /// - A `reference` that starts with a '?' also keeps the path.
    /// - A `reference` that starts with a '#' or is empty also keeps the query.
    /// - Any other `reference` is a relative path, which replaces the last segment of the path.
    ///
    /// The fragment of this URL is never kept & the resolved URL is normalized.
    ///
    /// # Note
    /// - A ':' char before the first '/', '?', or '#' char means the `reference` has a scheme.
    /// - So a relative path like `g:h` is read as a URL, which fails, & is written as `./g:h`.
    ///
    /// # Errors
    /// - The [ParseError] of the resolved URL if it is not a valid web-based URL.
    ///
    /// # RFC 3986
    /// <https://www.rfc-editor.org/rfc/rfc3986#section-5.2>
    pub fn join(&self, reference: &str) -> Result<Self, ParseError> {
        // The kept start of this URL & the `reference` are the resolved URL, not yet normalized.
        // The parser validates the `reference` & removes its dot-segments.
        let base: &str = &self.url[..self.kept_len(reference)];
        let mut url: String = String::with_capacity(base.len() + reference.len());
        url.push_str(base);
        url.push_str(reference);
        Self::try_from(url).map_err(|error| error.error())
    }

    /// Gets the length of the start of this URL that is kept when the `reference` is resolved.
    fn kept_len(&self, reference: &str) -> usize {
        match reference.as_bytes() {
            [] | [b'#', ..] => self.offsets.query_end as usize,
            [b'?', ..] => self.offsets.path_end as usize,
            // The ':' char after the scheme is kept, which the `//` of the `reference` follows.
            [b'/', b'/', ..] => self.offsets.scheme_len as usize + 1,
            [b'/', ..] => self.offsets.port_end as usize,
            _ if Self::has_scheme(reference) => 0,
            _ => {
                // The path starts with a '/', so its last '/' is always found.
                let path_end: usize = self.offsets.path_end as usize;
                let slash: Option<usize> = self.url[..path_end].rfind('/');
                slash.map_or(path_end, |slash| slash + 1)
            }
        }
    }

    /// Checks if the `reference` has a scheme.
    ///
    /// A scheme ends at a ':' char that comes before any '/', '?', or '#' char.
    fn has_scheme(reference: &str) -> bool {
        let end: Option<u8> = reference
            .bytes()
            .find(|c| matches!(c, b':' | b'/' | b'?' | b'#'));
        end == Some(b':')
    }
}

#[cfg(test)]
mod tests {
    use crate::ParseError::{
        InvalidFragment, InvalidHost, InvalidPath, InvalidPort, InvalidQuery, InvalidScheme,
        UserInfoNotSupported,
    };
    use crate::{ParseError, WebUrl};
    use std::str::FromStr;

    type TestCase<'a> = (&'a str, Result<&'a str, ParseError>);

    fn check(base: &str, test_cases: &[TestCase]) {
        let base: WebUrl = WebUrl::from_str(base).unwrap();
        for (reference, expected) in test_cases {
            let url: Result<WebUrl, ParseError> = base.join(reference);
            let result: Result<&str, ParseError> =
                url.as_ref().map(WebUrl::as_str).map_err(|error| *error);
            assert_eq!(result, *expected, "base={} reference={}", base, reference);
        }
    }

    #[test]
    fn join_rfc_normal() {
        // RFC 3986 section 5.4.1, with the path '/' added to a URL without one.
        let test_cases: &[TestCase] = &[
            ("g", Ok("http://a/b/c/g")),
            ("./g", Ok("http://a/b/c/g")),
            ("g/", Ok("http://a/b/c/g/")),
            ("/g", Ok("http://a/g")),
            ("//g", Ok("http://g/")),
            ("?y", Ok("http://a/b/c/d;p?y")),
            ("g?y", Ok("http://a/b/c/g?y")),
            ("#s", Ok("http://a/b/c/d;p?q#s")),
            ("g#s", Ok("http://a/b/c/g#s")),
            ("g?y#s", Ok("http://a/b/c/g?y#s")),
            (";x", Ok("http://a/b/c/;x")),
            ("g;x", Ok("http://a/b/c/g;x")),
            ("g;x?y#s", Ok("http://a/b/c/g;x?y#s")),
            ("", Ok("http://a/b/c/d;p?q")),
            (".", Ok("http://a/b/c/")),
            ("./", Ok("http://a/b/c/")),
            ("..", Ok("http://a/b/")),
            ("../", Ok("http://a/b/")),
            ("../g", Ok("http://a/b/g")),
            ("../..", Ok("http://a/")),
            ("../../", Ok("http://a/")),
            ("../../g", Ok("http://a/g")),
        ];
        check("http://a/b/c/d;p?q", test_cases);
    }

    #[test]
    fn join_rfc_abnormal() {
        // RFC 3986 section 5.4.2.
        let test_cases: &[TestCase] = &[
            ("../../../g", Ok("http://a/g")),
            ("../../../../g", Ok("http://a/g")),
            ("/./g", Ok("http://a/g")),
            ("/../g", Ok("http://a/g")),
            ("g.", Ok("http://a/b/c/g.")),
            (".g", Ok("http://a/b/c/.g")),
            ("g..", Ok("http://a/b/c/g..")),
            ("..g", Ok("http://a/b/c/..g")),
            ("./../g", Ok("http://a/b/g")),
            ("./g/.", Ok("http://a/b/c/g/")),
            ("g/./h", Ok("http://a/b/c/g/h")),
            ("g/../h", Ok("http://a/b/c/h")),
            ("g;x=1/./y", Ok("http://a/b/c/g;x=1/y")),
            ("g;x=1/../y", Ok("http://a/b/c/y")),
            ("g?y/./x", Ok("http://a/b/c/g?y/./x")),
            ("g?y/../x", Ok("http://a/b/c/g?y/../x")),
            ("g#s/./x", Ok("http://a/b/c/g#s/./x")),
            ("g#s/../x", Ok("http://a/b/c/g#s/../x")),
        ];
        check("http://a/b/c/d;p?q", test_cases);
    }

    #[test]
    fn join_scheme() {
        // A reference with a scheme is a URL on its own, so it must be a whole web-based URL.
        let test_cases: &[TestCase] = &[
            ("https://other/x?y#z", Ok("https://other/x?y#z")),
            ("HTTP://OTHER", Ok("http://other/")),
            ("s://h:0080/a/../b", Ok("s://h:80/b")),
            ("http://a/b/c/d;p?q#f", Ok("http://a/b/c/d;p?q#f")),
            // The scheme of the base URL does not make the reference a relative path.
            ("http:g", Err(InvalidScheme)),
            ("http:/g", Err(InvalidScheme)),
            ("g:h", Err(InvalidScheme)),
            ("mailto:user@host", Err(InvalidScheme)),
            // The scheme ends at the first ':' char, even when the text before it is not a scheme.
            (":g", Err(InvalidScheme)),
            ("1:g", Err(InvalidScheme)),
            ("a b:g", Err(InvalidScheme)),
            // A ':' char after a '/', '?', or '#' char does not end a scheme.
            ("./g:h", Ok("http://a/b/c/g:h")),
            ("g/h:i", Ok("http://a/b/c/g/h:i")),
            ("?y:z", Ok("http://a/b/c/d;p?y:z")),
            ("#s:t", Ok("http://a/b/c/d;p?q#s:t")),
        ];
        check("http://a/b/c/d;p?q#f", test_cases);
    }

    #[test]
    fn join_authority() {
        // A reference that starts with `//` only keeps the scheme.
        let test_cases: &[TestCase] = &[
            ("//other", Ok("https://other/")),
            ("//OTHER:0443/x?y#z", Ok("https://other:443/x?y#z")),
            ("//[0:0:0:0:0:0:0:1]/x", Ok("https://[::1]/x")),
            ("//other?y", Ok("https://other/?y")),
            ("//other/a/../b", Ok("https://other/b")),
            ("//", Err(InvalidHost)),
            ("///x", Err(InvalidHost)),
            ("//ho st/x", Err(InvalidHost)),
            ("//other:x/", Err(InvalidPort)),
            ("//user@other/x", Err(UserInfoNotSupported)),
        ];
        check("https://host:8443/a/b?q#f", test_cases);
    }

    #[test]
    fn join_base() {
        // The host & port are kept by a reference with no authority.
        let test_cases: &[TestCase] = &[
            ("x", Ok("https://host:8443/x")),
            ("/x", Ok("https://host:8443/x")),
            ("..", Ok("https://host:8443/")),
            ("?y", Ok("https://host:8443/?y")),
            ("#s", Ok("https://host:8443/#s")),
            ("", Ok("https://host:8443/")),
        ];
        check("https://host:8443", test_cases);

        // The fragment of the base URL is never kept & the query only by an empty path.
        let test_cases: &[TestCase] = &[
            ("", Ok("s://[::1]/a/b/?q")),
            ("#", Ok("s://[::1]/a/b/?q#")),
            ("?", Ok("s://[::1]/a/b/?")),
            ("x", Ok("s://[::1]/a/b/x")),
            ("./", Ok("s://[::1]/a/b/")),
            ("../x/", Ok("s://[::1]/a/x/")),
            ("/", Ok("s://[::1]/")),
        ];
        check("s://[::1]/a/b/?q#f", test_cases);

        // An encoded '/' char in the base path is not a segment separator.
        let test_cases: &[TestCase] = &[("x", Ok("http://h/a/x")), ("../x", Ok("http://h/x"))];
        check("http://h/a/b%2Fc", test_cases);
    }

    #[test]
    fn join_normalized() {
        // The resolved URL is normalized like a parsed URL.
        let test_cases: &[TestCase] = &[
            ("%7Euser/%41?%7e#%2f", Ok("http://h/a/~user/A?%7E#%2F")),
            ("x%2fy", Ok("http://h/a/x%2Fy")),
            // A dot-segment may spell its dots as `%2e`.
            ("%2e%2e/x", Ok("http://h/x")),
            ("%2E/x", Ok("http://h/a/x")),
            ("x/.%2e/%2e%2E/y", Ok("http://h/y")),
            // A reference that is not valid is an error for the part that it is in.
            ("x y", Err(InvalidPath)),
            ("/x y", Err(InvalidPath)),
            ("x%zz", Err(InvalidPath)),
            ("x\\y", Err(InvalidPath)),
            (" x", Err(InvalidPath)),
            ("?x y", Err(InvalidQuery)),
            ("x?%", Err(InvalidQuery)),
            ("#x y", Err(InvalidFragment)),
            ("x?y#z#", Err(InvalidFragment)),
            // An invalid segment is an error even when a ".." segment would remove it.
            ("x y/../z", Err(InvalidPath)),
        ];
        check("http://h/a/b?q#f", test_cases);
    }

    #[test]
    fn join_self() {
        // A URL resolved against any base URL is the URL itself.
        let base: WebUrl = WebUrl::from_str("http://base/x/y?z#w").unwrap();
        let test_cases: &[&str] = &[
            "http://host/",
            "https://host:8080/a/b?q#f",
            "s://[::1]/?#",
            "http://127.0.0.1/a%2Fb/~c",
        ];
        for url in test_cases {
            let expected: WebUrl = WebUrl::from_str(url).unwrap();
            assert_eq!(base.join(url), Ok(expected.clone()), "url={}", url);
            assert_eq!(expected.join(url), Ok(expected.clone()), "url={}", url);
        }
    }
}
