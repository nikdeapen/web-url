use crate::Error::InvalidUserInfo;
use crate::{Error, WebUrl, parse, percent_decode};
use alloc::borrow::Cow;
use alloc::string::String;
use core::fmt::{Debug, Formatter};

/// The user info of a web-based URL: `username[:password]`.
///
/// - A [WebUrl] never holds user info, so this is split off by [WebUrl::parse_with_user_info].
/// - It can also be created from its text & written into a URL with `to_url_string`.
/// - A plain username & password are written with [WebUrl::to_string_with_decoded_user_info].
/// - The text is percent-encoded, like the text of the component types.
/// - The text is kept as it is written, so `%7e` & `~` are different usernames to `Eq`.
/// - The `username` may be empty & the `password` may be empty or absent.
/// - The `Debug` output never shows the username or the password & there is no `Display` output.
///
/// # Examples
/// ```
/// use std::str::FromStr;
/// use web_url::{UserInfo, WebUrl};
///
/// let user_info: UserInfo = UserInfo::from_parts("user", Some("p%40ss")).unwrap();
/// assert_eq!(user_info.decoded_password().unwrap().as_deref(), Some("p@ss"));
///
/// let url: WebUrl = WebUrl::from_str("https://example.com/").unwrap();
/// assert_eq!(user_info.to_url_string(&url), "https://user:p%40ss@example.com/");
/// ```
///
/// # RFC 3986
/// The user info is `*( unreserved / pct-encoded / sub-delims / ":" )`.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-3.2.1>
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub struct UserInfo<'a> {
    username: &'a str,
    password: Option<&'a str>,
}

impl<'a> UserInfo<'a> {
    //! Validation

    /// Checks if the `username` is valid.
    ///
    /// A username never has a ':' char, since the username ends at the first one.
    #[must_use]
    pub const fn is_valid_username(username: &str) -> bool {
        parse::is_valid_chars(username.as_bytes(), "/?@:")
    }

    /// Checks if the `password` is valid.
    #[must_use]
    pub const fn is_valid_password(password: &str) -> bool {
        parse::is_valid_chars(password.as_bytes(), "/?@")
    }

    /// Checks if the `user_info` is valid.
    #[must_use]
    pub const fn is_valid(user_info: &str) -> bool {
        let (username, password) = parse::split_at_first(user_info, b':');
        Self::is_valid_parts(username, password)
    }

    /// Checks if the `username` & optional `password` are valid.
    const fn is_valid_parts(username: &str, password: Option<&str>) -> bool {
        Self::is_valid_username(username)
            && match password {
                Some(password) => Self::is_valid_password(password),
                None => true,
            }
    }
}

impl<'a> UserInfo<'a> {
    //! Construction

    /// Creates a new user info from the `user_info`, which is split at its first ':' char.
    ///
    /// # Errors
    /// - [Error::InvalidUserInfo] if the `user_info` is not valid.
    pub const fn new(user_info: &'a str) -> Result<Self, Error> {
        let (username, password) = parse::split_at_first(user_info, b':');
        Self::from_parts(username, password)
    }

    /// Creates a new user info from the `user_info`, which is split at its first ':' char.
    ///
    /// # Safety
    /// The `user_info` must be valid.
    #[inline]
    pub const unsafe fn new_unchecked(user_info: &'a str) -> Self {
        // A valid user info split at its first ':' char is a valid username & password.
        let (username, password) = parse::split_at_first(user_info, b':');
        unsafe { Self::from_parts_unchecked(username, password) }
    }

    /// Creates a new user info from the `username` & optional `password`.
    ///
    /// # Errors
    /// - [Error::InvalidUserInfo] if the `username` or `password` is not valid.
    pub const fn from_parts(username: &'a str, password: Option<&'a str>) -> Result<Self, Error> {
        if Self::is_valid_parts(username, password) {
            Ok(Self { username, password })
        } else {
            Err(InvalidUserInfo)
        }
    }

    /// Creates a new user info from the `username` & optional `password`.
    ///
    /// # Safety
    /// The `username` & `password` must be valid.
    pub const unsafe fn from_parts_unchecked(username: &'a str, password: Option<&'a str>) -> Self {
        debug_assert!(Self::is_valid_parts(username, password));

        Self { username, password }
    }

    /// Parses the user info from the bytes of a URL.
    ///
    /// # Errors
    /// - [Error::InvalidUserInfo] if the `user_info` is not valid.
    pub(crate) fn parse(user_info: &'a [u8]) -> Result<Self, Error> {
        // A valid user info is ASCII, so text that is not UTF-8 is not valid either.
        let user_info: &str = core::str::from_utf8(user_info).map_err(|_| InvalidUserInfo)?;
        Self::new(user_info)
    }
}

impl<'a> TryFrom<&'a str> for UserInfo<'a> {
    type Error = Error;

    fn try_from(user_info: &'a str) -> Result<Self, Self::Error> {
        Self::new(user_info)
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
    /// - [Error::InvalidUtf8] if the decoded username is not valid UTF-8.
    pub fn decoded_username(self) -> Result<Cow<'a, str>, Error> {
        percent_decode(self.username)
    }

    /// Gets the optional decoded password.
    ///
    /// # Errors
    /// - [Error::InvalidUtf8] if the decoded password is not valid UTF-8.
    pub fn decoded_password(self) -> Result<Option<Cow<'a, str>>, Error> {
        self.password.map(percent_decode).transpose()
    }
}

impl<'a> UserInfo<'a> {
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

impl<'a> Debug for UserInfo<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        // The username is hidden too, since some services put a token there.
        f.debug_struct("UserInfo")
            .field("username", &Redacted)
            .field("password", &self.password.map(|_| Redacted))
            .finish()
    }
}

/// The debug output in place of a username or a password.
#[must_use]
struct Redacted;

impl Debug for Redacted {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.write_str("<redacted>")
    }
}

#[cfg(test)]
mod tests {
    use crate::Error::{InvalidUserInfo, InvalidUtf8};
    use crate::{Error, UserInfo, WebUrl};
    use std::borrow::Cow;
    use std::format;
    use std::str::FromStr;
    use std::string::String;

    #[test]
    fn parse() {
        type Expected<'a> = Result<(&'a str, Option<&'a str>), Error>;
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

            // Text is split & validated the same way as the bytes of a URL.
            if let Ok(text) = std::str::from_utf8(input) {
                let result: Expected = UserInfo::try_from(text)
                    .map(|user_info| (user_info.username(), user_info.password()));
                assert_eq!(result, *expected, "text={}", text);
                assert_eq!(UserInfo::is_valid(text), expected.is_ok(), "text={}", text);
                if expected.is_ok() {
                    let user_info: UserInfo = unsafe { UserInfo::new_unchecked(text) };
                    assert_eq!(Ok(user_info), UserInfo::new(text), "text={}", text);
                }
            }
        }
    }

    #[test]
    fn from_parts() {
        // The username can't have a ':' char, since the username ends at the first one.
        let test_cases: &[((&str, Option<&str>), bool)] = &[
            (("user", None), true),
            (("", Some("")), true),
            (("user", Some("pa:ss")), true),
            (("u%3Ar", Some("p%40ss")), true),
            (("us:er", None), false),
            (("user", Some("p@ss")), false),
            (("us/er", None), false),
            (("user", Some("p?ss")), false),
            (("user", Some("%zz")), false),
        ];
        for ((username, password), expected) in test_cases {
            let message: String = format!("username={} password={:?}", username, password);
            let result: bool = UserInfo::from_parts(username, *password).is_ok();
            assert_eq!(result, *expected, "{}", message);

            let is_valid: bool = UserInfo::is_valid_username(username)
                && password.is_none_or(UserInfo::is_valid_password);
            assert_eq!(is_valid, *expected, "{}", message);
            if *expected {
                let user_info: UserInfo =
                    unsafe { UserInfo::from_parts_unchecked(username, *password) };
                assert_eq!(user_info.username(), *username, "{}", message);
                assert_eq!(user_info.password(), *password, "{}", message);
            }
        }
    }

    #[test]
    fn decoded() {
        type Expected<'a> = (Result<&'a str, Error>, Result<Option<&'a str>, Error>);
        let test_cases: &[(&str, Expected)] = &[
            // A '+' char is not a space, since the user info is not form-encoded.
            (
                "u%40x+y:p%3Ass%20word+",
                (Ok("u@x+y"), Ok(Some("p:ss word+"))),
            ),
            ("user", (Ok("user"), Ok(None))),
            ("user:", (Ok("user"), Ok(Some("")))),
            ("%ff:%c3", (Err(InvalidUtf8), Err(InvalidUtf8))),
        ];
        for (input, (username, password)) in test_cases {
            let user_info: UserInfo = UserInfo::new(input).unwrap();
            let expected: Result<Cow<str>, Error> = username.map(Cow::Borrowed);
            assert_eq!(user_info.decoded_username(), expected, "input={}", input);
            let expected: Result<Option<Cow<str>>, Error> =
                password.map(|password| password.map(Cow::Borrowed));
            assert_eq!(user_info.decoded_password(), expected, "input={}", input);
        }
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
            let url: WebUrl = WebUrl::from_str(url).unwrap();
            let result: String = user_info.to_url_string(&url);
            let message: String = format!("user_info={} url={}", input.escape_ascii(), url);
            assert_eq!(result, *expected, "{}", message);

            // The string reads back as the same URL & user info.
            let parsed: (WebUrl, Option<UserInfo>) =
                WebUrl::parse_with_user_info(result.as_bytes()).unwrap();
            assert_eq!(parsed, (url, Some(user_info)), "{}", message);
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
