use crate::Error::InvalidScheme;
use crate::parse::{Parts, finalize_web_url_unchecked, user_info_range, write_normalized};
use crate::{Error, UserInfo, ValueError, WebUrl};
use alloc::string::String;
use alloc::vec::Vec;
use core::str::FromStr;

impl WebUrl {
    //! Parse

    /// Parses a [WebUrl] from the `text`.
    ///
    /// A web-based URL is ASCII, so the `text` is checked as ASCII rather than as UTF-8.
    ///
    /// # Errors
    /// - The [Error] of the first invalid part, the same as `from_str` gives for the `text`.
    /// - A byte that is not ASCII is invalid in every part, even in an invalid UTF-8 sequence.
    pub fn parse(text: &[u8]) -> Result<Self, Error> {
        if text.is_ascii() {
            let text: &str = unsafe { core::str::from_utf8_unchecked(text) };
            Self::from_str(text)
        } else {
            // A char that is not ASCII is invalid in every part, so this fails & builds no URL.
            // Each invalid UTF-8 sequence is replaced by U+FFFD, which is not ASCII either.
            Self::from_str(&String::from_utf8_lossy(text))
        }
    }

    /// Parses a [WebUrl] from the `text`, which may have user info that is split off.
    ///
    /// - The user info is returned on its own, since a [WebUrl] never holds it.
    /// - The user info runs to the last '@' char of the authority.
    ///
    /// # Errors
    /// The error of the first invalid part, in URL order:
    /// - [Error::InvalidScheme] if the scheme is not valid.
    /// - [Error::InvalidUserInfo] if the user info is not valid.
    /// - The [Error] of any other part, the same as `parse` gives for the URL without it.
    pub fn parse_with_user_info(text: &[u8]) -> Result<(Self, Option<UserInfo<'_>>), Error> {
        let Some(range) = user_info_range(text) else {
            return Self::parse(text).map(|url| (url, None));
        };

        let url: Vec<u8> = [&text[..range.start], &text[range.end + 1..]].concat();
        let url: Result<Self, Error> = Self::parse(&url);
        // The scheme is the only part before the user info, so only its error comes first.
        if matches!(url, Err(InvalidScheme)) {
            return Err(InvalidScheme);
        }
        let user_info: UserInfo = UserInfo::parse(&text[range])?;
        Ok((url?, Some(user_info)))
    }
}

impl WebUrl {
    //! Normalization
    //!
    //! - The URL is validated before it is built, so invalid input never allocates.
    //! - The normalized length is known from the parts, so a new string is exactly sized.

    /// Gets the normalized string for the parsed URL `s`, apart from its letter case.
    fn normalized_str(s: &str, parts: Parts) -> String {
        if parts.is_normalized() {
            // The string is already normalized so it is copied whole rather than rebuilt.
            String::from(s)
        } else {
            let mut url: String = String::with_capacity(parts.normalized_len(s.len()));
            write_normalized(s, parts, &mut url);
            url
        }
    }

    /// Normalizes the parsed URL `s` in place when it can, apart from its letter case.
    fn normalized_string(s: String, parts: Parts) -> String {
        if parts.is_normalized() {
            // The string is already normalized so it is reused without allocating.
            s
        } else if !parts.needs_rewrite() {
            // Only the '/' is missing, so the exact reservation grows the string at most once.
            let mut url: String = s;
            url.reserve_exact(1);
            url.insert(parts.slash_index(), '/');
            url
        } else {
            // The host, port, or path changes length, so the string is rebuilt.
            Self::normalized_str(s.as_str(), parts)
        }
    }
}

impl FromStr for WebUrl {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts: Parts = Parts::parse(s)?;
        let url: String = Self::normalized_str(s, parts);
        Ok(unsafe { finalize_web_url_unchecked(url, parts) })
    }
}

impl TryFrom<&str> for WebUrl {
    type Error = Error;

    fn try_from(s: &str) -> Result<Self, Self::Error> {
        Self::from_str(s)
    }
}

impl TryFrom<String> for WebUrl {
    type Error = ValueError<String>;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        // The URL is validated before it is modified, so the string is returned unchanged on error.
        let parts: Parts = match Parts::parse(s.as_str()) {
            Ok(parts) => parts,
            Err(error) => return Err(ValueError::new(s, error)),
        };
        let url: String = Self::normalized_string(s, parts);
        Ok(unsafe { finalize_web_url_unchecked(url, parts) })
    }
}

#[cfg(test)]
mod tests {
    use crate::Error::{
        InvalidFragment, InvalidHost, InvalidPath, InvalidPort, InvalidQuery, InvalidScheme,
        InvalidUserInfo, UserInfoNotSupported,
    };
    use crate::{Error, UserInfo, ValueError, WebUrl};
    use std::str::FromStr;
    use std::string::{String, ToString};

    type TestCase<'a> = (&'a str, Result<&'a str, Error>);

    #[test]
    fn parse() {
        let test_cases: &[TestCase] = &[
            // A normalized URL parses unchanged.
            ("http://host/", Ok("http://host/")),
            ("http://host/p?q#f", Ok("http://host/p?q#f")),
            // The scheme & host are lowercased; the path, query, & fragment keep their case.
            ("HTTP://HOST/P?Q#F", Ok("http://host/P?Q#F")),
            ("HTTP://HOST", Ok("http://host/")),
            ("HTTP://HOST:0080/P", Ok("http://host:80/P")),
            // A URL parsed without a path gets the path '/'.
            ("http://host", Ok("http://host/")),
            ("http://host?q", Ok("http://host/?q")),
            ("http://host#f", Ok("http://host/#f")),
            ("http://host?q#f", Ok("http://host/?q#f")),
            ("http://host:80", Ok("http://host:80/")),
            // An empty port is dropped along with its ':' & the leading zeros are stripped.
            ("http://host:/p", Ok("http://host/p")),
            ("http://host:?q", Ok("http://host/?q")),
            ("http://host:0080/p", Ok("http://host:80/p")),
            ("http://host:0/p", Ok("http://host:0/p")),
            // An IP address host is rewritten in its canonical form.
            ("http://[0:0:0:0:0:0:0:1]/p", Ok("http://[::1]/p")),
            ("http://[::FFFF:1.2.3.4]/", Ok("http://[::ffff:1.2.3.4]/")),
            // The path dot-segments are removed.
            ("http://host/a/../b", Ok("http://host/b")),
            ("http://host/a/./b/", Ok("http://host/a/b/")),
            // A dot may be spelled `%2e` in the path; it stays an octet in the query & fragment.
            ("http://host/a/%2e%2e/b", Ok("http://host/b")),
            ("http://host/a/%2E/b/.%2e", Ok("http://host/a/")),
            (
                "http://host/%2e%2e?%2e%2e#%2e%2e",
                Ok("http://host/?%2E%2E#%2E%2E"),
            ),
            // The octet of an unreserved char is decoded in the path.
            ("http://host/%7Euser", Ok("http://host/~user")),
            ("http://host/%7euser/%41%2d%5a", Ok("http://host/~user/A-Z")),
            ("http://host/a%2eb/%2e%2e%2e", Ok("http://host/a.b/...")),
            // Any other octet in the path has its hex digits uppercased.
            (
                "http://host/a%2fb/caf%c3%a9",
                Ok("http://host/a%2Fb/caf%C3%A9"),
            ),
            ("http://host/a%2Fb%20c", Ok("http://host/a%2Fb%20c")),
            ("http://host/%25%2541", Ok("http://host/%25%2541")),
            ("HTTP://HOST:0080/%61/../%2f", Ok("http://host:80/%2F")),
            (
                "http://host/%7e%2f?%7e%2f#%7e%2f",
                Ok("http://host/~%2F?%7E%2F#%7E%2F"),
            ),
            // An octet in the query or fragment has its hex digits uppercased & is never decoded.
            ("http://host?%7e%2f", Ok("http://host/?%7E%2F")),
            ("http://host#%7e%2f", Ok("http://host/#%7E%2F")),
            (
                "http://host/p?a=%c3%a9#%e2%9c%93",
                Ok("http://host/p?a=%C3%A9#%E2%9C%93"),
            ),
            (
                "http://host/p?a=%41%2D%5A#%7E",
                Ok("http://host/p?a=%41%2D%5A#%7E"),
            ),
            ("http://host/p?%25af#%25af", Ok("http://host/p?%25af#%25af")),
            (
                "http://host/p#:~:text=a%2db",
                Ok("http://host/p#:~:text=a%2Db"),
            ),
            (
                "HTTP://HOST:0080?A=%aB#%cD",
                Ok("http://host:80/?A=%AB#%CD"),
            ),
            // The error names the most specific part that can be blamed.
            ("", Err(InvalidScheme)),
            ("no-scheme", Err(InvalidScheme)),
            ("not a url", Err(InvalidScheme)),
            ("http:/host", Err(InvalidScheme)),
            ("http://user:pass@host/", Err(UserInfoNotSupported)),
            ("http://trusted.com@evil.com/", Err(UserInfoNotSupported)),
            ("http://user@ho st:bad/", Err(UserInfoNotSupported)),
            ("http://", Err(InvalidHost)),
            ("http://ho st/", Err(InvalidHost)),
            ("http://[::1/", Err(InvalidHost)),
            ("http://host:x/", Err(InvalidPort)),
            ("http://host:bad", Err(InvalidPort)),
            ("http://host:65536/", Err(InvalidPort)),
            ("http://[::1]:80]/", Err(InvalidPort)),
            ("http://[::1]:x]/", Err(InvalidPort)),
            ("http://host:80:80/", Err(InvalidPort)),
            ("http://host:8o:80/", Err(InvalidPort)),
            ("http://ho st:80:80/", Err(InvalidHost)),
            ("http://host/p q", Err(InvalidPath)),
            ("http://host/p?q q", Err(InvalidQuery)),
            ("http://host/p#f f", Err(InvalidFragment)),
        ];

        for (input, expected) in test_cases {
            let url: Result<WebUrl, Error> = WebUrl::from_str(input);
            let result: Result<&str, Error> =
                url.as_ref().map(WebUrl::as_str).map_err(|error| *error);
            assert_eq!(result, *expected, "from_str input={}", input);

            let url: Result<WebUrl, Error> = WebUrl::try_from(*input);
            let result: Result<&str, Error> =
                url.as_ref().map(WebUrl::as_str).map_err(|error| *error);
            assert_eq!(result, *expected, "try_from(&str) input={}", input);

            let url: Result<WebUrl, Error> = WebUrl::parse(input.as_bytes());
            let result: Result<&str, Error> =
                url.as_ref().map(WebUrl::as_str).map_err(|error| *error);
            assert_eq!(result, *expected, "parse input={}", input);

            let url: Result<WebUrl, ValueError<String>> = WebUrl::try_from(input.to_string());
            let result: Result<&str, Error> = url.as_ref().map(WebUrl::as_str).map_err(|error| {
                assert_eq!(error.value(), *input, "recovered input={}", input);
                error.error()
            });
            assert_eq!(result, *expected, "try_from(String) input={}", input);
        }
    }

    #[test]
    fn parse_not_ascii() {
        // A byte that is not ASCII is invalid in every part, so the error is the one of its part.
        let test_cases: &[(&[u8], Error)] = &[
            (b"\xffhttp://host/", InvalidScheme),
            (b"http://\xff@host/", UserInfoNotSupported),
            (b"http://ho\xffst/", InvalidHost),
            (b"http://host:8\xff/", InvalidPort),
            (b"http://host/\xff", InvalidPath),
            (b"http://host/?\xff", InvalidQuery),
            (b"http://host/#\xff", InvalidFragment),
            // A char that is valid UTF-8 is invalid in the same way.
            (b"http://h\xc3\xa9/", InvalidHost),
            (b"http://host/caf\xc3\xa9", InvalidPath),
            // An invalid part before the byte is still the error.
            (b"http://host:x/\xff", InvalidPort),
        ];
        for (input, expected) in test_cases {
            let result: Result<WebUrl, Error> = WebUrl::parse(input);
            assert_eq!(result, Err(*expected), "input={}", input.escape_ascii());
        }
    }

    #[test]
    fn parse_with_user_info() {
        type Expected<'a> = Result<(&'a str, Option<(&'a str, Option<&'a str>)>), Error>;
        let test_cases: &[(&[u8], Expected)] = &[
            // A URL without user info is parsed like `parse` does.
            (b"http://host/", Ok(("http://host/", None))),
            (b"HTTP://HOST", Ok(("http://host/", None))),
            (
                b"http://host/@x?a@b#c@d",
                Ok(("http://host/@x?a@b#c@d", None)),
            ),
            // The user info is split off & the rest is normalized as usual.
            (
                b"http://user@host/",
                Ok(("http://host/", Some(("user", None)))),
            ),
            (
                b"http://user:pass@host/",
                Ok(("http://host/", Some(("user", Some("pass"))))),
            ),
            (
                b"HTTP://User:Pass@HOST:0080",
                Ok(("http://host:80/", Some(("User", Some("Pass"))))),
            ),
            (
                b"http://user:pa:ss@[::1]/p?q#f",
                Ok(("http://[::1]/p?q#f", Some(("user", Some("pa:ss"))))),
            ),
            (
                b"http://user:@host/",
                Ok(("http://host/", Some(("user", Some(""))))),
            ),
            (
                b"http://:pass@host/",
                Ok(("http://host/", Some(("", Some("pass"))))),
            ),
            (b"http://@host/", Ok(("http://host/", Some(("", None))))),
            (
                b"http://u%40x:p%3Ass@host/",
                Ok(("http://host/", Some(("u%40x", Some("p%3Ass"))))),
            ),
            // The user info runs to the last '@' char, so an earlier one makes it invalid.
            (b"http://a@b@host/", Err(InvalidUserInfo)),
            (b"http://us er@host/", Err(InvalidUserInfo)),
            (b"http://user%zz@host/", Err(InvalidUserInfo)),
            (b"http://us\xffer@host/", Err(InvalidUserInfo)),
            // The parts are blamed in URL order: the scheme, the user info, & then the rest.
            (b"ht tp://us er@host/", Err(InvalidScheme)),
            (b"http://us er@ho st/", Err(InvalidUserInfo)),
            (b"http://user@ho st/", Err(InvalidHost)),
            (b"http://user@", Err(InvalidHost)),
            (b"http://user@host:x/", Err(InvalidPort)),
            (b"http://user@host/p q", Err(InvalidPath)),
            (b"http://user@host/\xff", Err(InvalidPath)),
        ];
        for (input, expected) in test_cases {
            let result: Result<(WebUrl, Option<UserInfo>), Error> =
                WebUrl::parse_with_user_info(input);
            let result: Expected = result.as_ref().map_err(|error| *error).map(|(url, info)| {
                let info: Option<(&str, Option<&str>)> =
                    info.map(|info| (info.username(), info.password()));
                (url.as_str(), info)
            });
            assert_eq!(result, *expected, "input={}", input.escape_ascii());
        }
    }

    #[test]
    fn equivalent() {
        // The URLs are equal when they only differ in a way that is normalized.
        let test_cases: &[(&str, &str, bool)] = &[
            ("http://host/%7Euser", "http://host/~user", true),
            ("http://host/%61%2D%5F", "http://host/a-_", true),
            ("http://host/a%2fb", "http://host/a%2Fb", true),
            ("http://host/a/%2e%2e/b", "http://host/b", true),
            // A reserved char is not equivalent to its octet.
            ("http://host/a%2Fb", "http://host/a/b", false),
            ("http://host/a%3Fb", "http://host/a?b", false),
            ("http://host/a%20b", "http://host/a+b", false),
            // An octet is never decoded twice.
            ("http://host/%2561", "http://host/%61", false),
            // The hex digits of an octet in the query or fragment are equivalent in either case.
            ("http://host/?a=%2f", "http://host/?a=%2F", true),
            ("http://host/#%c3%a9", "http://host/#%C3%A9", true),
            // An octet in the query or fragment is never decoded.
            ("http://host/?%7e", "http://host/?~", false),
            ("http://host/#%7E", "http://host/#~", false),
            ("http://host/#a%2Db", "http://host/#a-b", false),
            // The other letters of the query & fragment keep their case.
            ("http://host/?a=B", "http://host/?a=b", false),
            ("http://host/#F", "http://host/#f", false),
        ];
        for (a, b, expected) in test_cases {
            let result: bool = WebUrl::from_str(a).unwrap() == WebUrl::from_str(b).unwrap();
            assert_eq!(result, *expected, "a={} b={}", a, b);
        }
    }

    #[test]
    fn parse_string_in_place() {
        // A string that only needs its letter case changed or its '/' added keeps its buffer.
        let test_cases: &[(&str, &str)] = &[
            ("http://host/p", "http://host/p"),
            ("HTTP://HOST/P", "http://host/P"),
            ("http://host/%2f?%2f#%2f", "http://host/%2F?%2F#%2F"),
            ("HTTP://HOST", "http://host/"),
            ("http://host?q#f", "http://host/?q#f"),
        ];
        for (input, expected) in test_cases {
            // The spare byte of capacity fits the '/', so it is added without a new buffer.
            let mut s: String = String::with_capacity(input.len() + 1);
            s.push_str(input);
            let buffer: *const u8 = s.as_ptr();

            let url: WebUrl = WebUrl::try_from(s).unwrap();
            assert_eq!(url.as_str(), *expected, "input={}", input);
            assert_eq!(url.as_str().as_ptr(), buffer, "input={}", input);
        }
    }

    #[test]
    fn round_trip() {
        let canonical: &[&str] = &[
            "http://host/",
            "http://host/a%2Fb/~c%20d/...?%7E%2F#%7E%2F",
            "http://host//",
            "http://host/p?q#f",
            "http://host:8080/a/b?x=1&y=2#z",
            "http://host:0/p",
            "http://127.0.0.1/p",
            "http://[::1]:80/p",
            "s://host/?#",
        ];

        for input in canonical {
            let value: WebUrl = input.parse().unwrap();
            assert_eq!(value.to_string(), *input, "input={}", input);
        }
    }
}
