use crate::ParseError::InvalidUserInfo;
use crate::{ParseError, WebUrl, parse, percent_decode};
use alloc::borrow::Cow;
use alloc::string::String;
use core::fmt::{Debug, Formatter};

/// The user info of a web-based URL: `username[:password]`.
///
/// - A [WebUrl] never holds user info, so this is split off by [WebUrl::parse_with_user_info].
/// - The `username` may be empty & the `password` may be empty or absent.
/// - The `Debug` output never shows the username or the password & there is no `Display` output.
///
/// # RFC 3986
/// The user info is `*( unreserved / pct-encoded / sub-delims / ":" )`.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-3.2.1>
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct UserInfo<'a> {
    username: &'a str,
    password: Option<&'a str>,
}

impl<'a> UserInfo<'a> {
    //! Construction

    /// Parses the `user_info`, which is split into the username & password at its first ':' char.
    ///
    /// # Errors
    /// - [ParseError::InvalidUserInfo] if the `user_info` is not valid.
    pub(crate) fn parse(user_info: &'a [u8]) -> Result<Self, ParseError> {
        if !parse::is_valid_chars(user_info, "/?@") {
            return Err(InvalidUserInfo);
        }

        // The valid chars are ASCII, so the user info is valid UTF-8.
        debug_assert!(user_info.is_ascii());
        let user_info: &str = unsafe { core::str::from_utf8_unchecked(user_info) };
        let (username, password) = match user_info.split_once(':') {
            Some((username, password)) => (username, Some(password)),
            None => (user_info, None),
        };
        Ok(Self { username, password })
    }
}

impl<'a> UserInfo<'a> {
    //! Properties

    /// Gets the username.
    #[must_use]
    pub const fn username(self) -> &'a str {
        self.username
    }

    /// Gets the optional password.
    #[must_use]
    pub const fn password(self) -> Option<&'a str> {
        self.password
    }
}

impl<'a> UserInfo<'a> {
    //! Decoding
    //!
    //! A '+' char is not a space here, since the user info is not form-encoded.

    /// Gets the decoded username.
    ///
    /// # Errors
    /// - [ParseError::InvalidUtf8] if the decoded username is not valid UTF-8.
    pub fn decoded_username(self) -> Result<Cow<'a, str>, ParseError> {
        percent_decode(self.username)
    }

    /// Gets the optional decoded password.
    ///
    /// # Errors
    /// - [ParseError::InvalidUtf8] if the decoded password is not valid UTF-8.
    pub fn decoded_password(self) -> Result<Option<Cow<'a, str>>, ParseError> {
        self.password.map(percent_decode).transpose()
    }
}

impl UserInfo<'_> {
    //! Writing

    /// Writes the `url` with this user info after its `//`.
    ///
    /// The result is a string rather than a [WebUrl], since a [WebUrl] never holds user info.
    #[must_use]
    pub fn to_url_string(self, url: &WebUrl) -> String {
        let (before, after) = url
            .as_str()
            .split_at(url.scheme().as_str().len() + "://".len());
        let password_len: usize = self.password.map_or(0, |password| 1 + password.len());
        let len: usize = before.len() + self.username.len() + password_len + 1 + after.len();

        let mut s: String = String::with_capacity(len);
        s.push_str(before);
        s.push_str(self.username);
        if let Some(password) = self.password {
            s.push(':');
            s.push_str(password);
        }
        s.push('@');
        s.push_str(after);
        s
    }
}

impl Debug for UserInfo<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        // The username is hidden too, since some services put a token there.
        f.debug_struct("UserInfo")
            .field("username", &Redacted)
            .field("password", &self.password.map(|_| Redacted))
            .finish()
    }
}

/// The debug output in place of a username or a password.
struct Redacted;

impl Debug for Redacted {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.write_str("<redacted>")
    }
}

#[cfg(test)]
mod tests {
    use crate::ParseError::{InvalidUserInfo, InvalidUtf8};
    use crate::{ParseError, UserInfo, WebUrl};
    use std::str::FromStr;

    #[test]
    fn parse() {
        type Expected<'a> = Result<(&'a str, Option<&'a str>), ParseError>;
        let test_cases: &[(&[u8], Expected)] = &[
            (b"", Ok(("", None))),
            (b"user", Ok(("user", None))),
            (b"user:", Ok(("user", Some("")))),
            (b":pass", Ok(("", Some("pass")))),
            (b"user:pass", Ok(("user", Some("pass")))),
            // The username ends at the first ':' char, so the password may have more of them.
            (b"user:pa:ss", Ok(("user", Some("pa:ss")))),
            (b"-._~!$&'()*+,;=", Ok(("-._~!$&'()*+,;=", None))),
            (b"u%40x:p%3Ass", Ok(("u%40x", Some("p%3Ass")))),
            // A char outside the RFC 3986 set is invalid, even in an octet's place.
            (b"a@b", Err(InvalidUserInfo)),
            (b"us er", Err(InvalidUserInfo)),
            (b"user/x", Err(InvalidUserInfo)),
            (b"user?x", Err(InvalidUserInfo)),
            (b"user#x", Err(InvalidUserInfo)),
            (b"user%zz", Err(InvalidUserInfo)),
            (b"user%2", Err(InvalidUserInfo)),
            (b"us\xc3\xa9r", Err(InvalidUserInfo)),
            (b"us\xffr", Err(InvalidUserInfo)),
        ];
        for (input, expected) in test_cases {
            let result: Expected = UserInfo::parse(input)
                .map(|user_info| (user_info.username(), user_info.password()));
            assert_eq!(result, *expected, "input={}", input.escape_ascii());
        }
    }

    #[test]
    fn decoded() {
        let user_info: UserInfo = UserInfo::parse(b"u%40x+y:p%3Ass%20word+").unwrap();
        assert_eq!(user_info.decoded_username().unwrap(), "u@x+y");
        assert_eq!(user_info.decoded_password().unwrap().unwrap(), "p:ss word+");

        let user_info: UserInfo = UserInfo::parse(b"user").unwrap();
        assert_eq!(user_info.decoded_password(), Ok(None));

        let user_info: UserInfo = UserInfo::parse(b"%ff:%c3").unwrap();
        assert_eq!(user_info.decoded_username(), Err(InvalidUtf8));
        assert_eq!(user_info.decoded_password(), Err(InvalidUtf8));
    }

    #[test]
    fn to_url_string() {
        let test_cases: &[(&[u8], &str, &str)] = &[
            (b"user:pass", "http://host/", "http://user:pass@host/"),
            (b"user", "http://host:80/p?q#f", "http://user@host:80/p?q#f"),
            (b"user:", "http://[::1]/", "http://user:@[::1]/"),
            (b"", "http://host/", "http://@host/"),
            (b"u%40x:p%3A", "s://host/", "s://u%40x:p%3A@host/"),
        ];
        for (input, url, expected) in test_cases {
            let user_info: UserInfo = UserInfo::parse(input).unwrap();
            let result: String = user_info.to_url_string(&WebUrl::from_str(url).unwrap());
            let message: String = format!("user_info={} url={}", input.escape_ascii(), url);
            assert_eq!(result, *expected, "{}", message);
        }
    }

    #[test]
    fn debug() {
        // Only whether there is a password is shown.
        let test_cases: &[(&[u8], &str)] = &[
            (
                b"user:secret",
                "UserInfo { username: <redacted>, password: Some(<redacted>) }",
            ),
            (
                b"token",
                "UserInfo { username: <redacted>, password: None }",
            ),
            (b"", "UserInfo { username: <redacted>, password: None }"),
        ];
        for (input, expected) in test_cases {
            let user_info: UserInfo = UserInfo::parse(input).unwrap();
            let debug: String = format!("{:?}", user_info);
            assert_eq!(debug, *expected, "input={}", input.escape_ascii());
        }
    }
}
