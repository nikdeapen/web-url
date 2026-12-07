use core::fmt::{Display, Formatter};

/// An error parsing or decoding a web-based URL or one of its parts.
#[non_exhaustive]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub enum ParseError {
    /// The scheme is invalid.
    InvalidScheme,

    /// The URL has user info, which a [WebUrl](crate::WebUrl) never holds.
    ///
    /// The user info can be split off with `WebUrl::parse_with_user_info`.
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

#[cfg(test)]
mod tests {
    use crate::ParseError;

    #[test]
    fn display() {
        let test_cases: &[(ParseError, &str)] = &[
            (ParseError::InvalidScheme, "invalid scheme"),
            (
                ParseError::UserInfoNotSupported,
                "user info is not supported",
            ),
            (ParseError::InvalidUserInfo, "invalid user info"),
            (ParseError::InvalidHost, "invalid host"),
            (ParseError::InvalidPort, "invalid port"),
            (ParseError::InvalidPath, "invalid path"),
            (ParseError::InvalidPathSegment, "invalid path segment"),
            (ParseError::InvalidQuery, "invalid query"),
            (ParseError::InvalidQueryParam, "invalid query parameter"),
            (ParseError::InvalidFragment, "invalid fragment"),
            (ParseError::UrlTooLong, "URL too long (>= 4 GiB)"),
            (ParseError::InvalidUtf8, "invalid UTF-8"),
        ];
        for (error, expected) in test_cases {
            assert_eq!(error.to_string(), *expected, "error={:?}", error);
        }
    }

    #[test]
    fn display_padding() {
        // The message is padded like a string.
        let error: ParseError = ParseError::InvalidHost;
        assert_eq!(format!("{:>14}|", error), "  invalid host|");
        assert_eq!(format!("{:<14}|", error), "invalid host  |");
        assert_eq!(format!("{:.7}|", error), "invalid|");
    }
}
