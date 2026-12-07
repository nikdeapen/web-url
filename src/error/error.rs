use core::fmt::{Display, Formatter};

/// An error parsing, changing, or decoding a web-based URL or one of its parts.
///
/// # Examples
/// ```
/// use web_url::{Error, WebUrl};
///
/// let error: Error = WebUrl::parse(b"https://example.com/a b").unwrap_err();
/// assert_eq!(error, Error::InvalidPath);
/// assert_eq!(error.to_string(), "invalid path");
/// ```
#[non_exhaustive]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub enum Error {
    /// The scheme is invalid.
    InvalidScheme,

    /// The URL has user info, which a [WebUrl](crate::WebUrl) never holds.
    ///
    /// It can be split off by [WebUrl::parse_with_user_info](crate::WebUrl::parse_with_user_info).
    UserInfoNotSupported,

    /// The user info is invalid.
    InvalidUserInfo,

    /// The host is invalid.
    InvalidHost,

    /// The port is invalid.
    InvalidPort,

    /// The path is invalid.
    InvalidPath,

    /// The path segment is invalid.
    InvalidPathSegment,

    /// The query is invalid.
    InvalidQuery,

    /// The query parameter is invalid.
    InvalidQueryParam,

    /// The fragment is invalid.
    InvalidFragment,

    /// The normalized URL is longer than [WebUrl::MAX_LEN](crate::WebUrl::MAX_LEN).
    UrlTooLong,

    /// The decoded text is not valid UTF-8.
    InvalidUtf8,
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        let s: &str = match self {
            Self::InvalidScheme => "invalid scheme",
            Self::UserInfoNotSupported => "user info is not supported",
            Self::InvalidUserInfo => "invalid user info",
            Self::InvalidHost => "invalid host",
            Self::InvalidPort => "invalid port",
            Self::InvalidPath => "invalid path",
            Self::InvalidPathSegment => "invalid path segment",
            Self::InvalidQuery => "invalid query",
            Self::InvalidQueryParam => "invalid query parameter",
            Self::InvalidFragment => "invalid fragment",
            Self::UrlTooLong => "URL too long (>= 4 GiB)",
            Self::InvalidUtf8 => "invalid UTF-8",
        };
        f.pad(s)
    }
}

impl core::error::Error for Error {}

#[cfg(test)]
mod tests {
    use crate::Error;
    use std::boxed::Box;
    use std::format;
    use std::string::ToString;

    #[test]
    fn display() {
        let test_cases: &[(Error, &str)] = &[
            (Error::InvalidScheme, "invalid scheme"),
            (Error::UserInfoNotSupported, "user info is not supported"),
            (Error::InvalidUserInfo, "invalid user info"),
            (Error::InvalidHost, "invalid host"),
            (Error::InvalidPort, "invalid port"),
            (Error::InvalidPath, "invalid path"),
            (Error::InvalidPathSegment, "invalid path segment"),
            (Error::InvalidQuery, "invalid query"),
            (Error::InvalidQueryParam, "invalid query parameter"),
            (Error::InvalidFragment, "invalid fragment"),
            (Error::UrlTooLong, "URL too long (>= 4 GiB)"),
            (Error::InvalidUtf8, "invalid UTF-8"),
        ];
        for (error, expected) in test_cases {
            assert_eq!(error.to_string(), *expected, "error={:?}", error);
        }
    }

    #[test]
    fn display_padding() {
        // The message is padded like a string.
        let error: Error = Error::InvalidHost;
        assert_eq!(format!("{:>14}|", error), "  invalid host|");
        assert_eq!(format!("{:<14}|", error), "invalid host  |");
        assert_eq!(format!("{:.7}|", error), "invalid|");
    }

    #[test]
    fn std_error() {
        let error: Box<dyn std::error::Error> = Box::new(Error::InvalidHost);
        assert_eq!(error.to_string(), "invalid host");
        assert!(error.source().is_none());
    }
}
