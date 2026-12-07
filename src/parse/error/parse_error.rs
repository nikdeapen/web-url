use core::fmt::{Display, Formatter};

/// An error parsing a web-based URL.
#[non_exhaustive]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub enum ParseError {
    /// The scheme is invalid.
    InvalidScheme,

    /// The URL has user info, which is not supported.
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

    /// The URL is too long. (must be under 4 GiB)
    UrlTooLong,

    /// The decoded text is not valid UTF-8.
    InvalidUtf8,
}

impl Display for ParseError {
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

impl core::error::Error for ParseError {}
