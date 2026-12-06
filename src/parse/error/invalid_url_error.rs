use crate::ParseError;
use alloc::borrow::Cow;
use alloc::string::String;
use core::fmt::{Debug, Display, Formatter};
use core::ops::Range;

/// A [ParseError] with the associated owned URL string.
///
/// # Debug
/// The debug output has the URL without its user info, which often holds credentials.
/// The `url` & `into_url` fns still have the whole URL.
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub struct InvalidUrlError {
    error: ParseError,
    url: String,
}

impl InvalidUrlError {
    //! Construction

    /// Creates a new [InvalidUrlError].
    pub(crate) const fn new(error: ParseError, url: String) -> Self {
        Self { error, url }
    }
}

impl InvalidUrlError {
    //! Properties

    /// Gets the parse error.
    #[must_use]
    pub const fn error(&self) -> ParseError {
        self.error
    }

    /// Gets the invalid URL string.
    #[must_use]
    pub const fn url(&self) -> &str {
        self.url.as_str()
    }
}

impl InvalidUrlError {
    //! Redaction
    //!
    //! The URL is invalid, so the user info is found by its shape rather than by parsing.

    /// Gets the URL string without its user info.
    fn redacted_url(&self) -> Cow<'_, str> {
        let url: &str = self.url.as_str();
        match Self::user_info(url) {
            Some(range) => Cow::Owned([&url[..range.start], &url[range.end..]].concat()),
            None => Cow::Borrowed(url),
        }
    }

    /// Gets the range of the user info in the `url`, which includes its '@' char.
    ///
    /// The user info is everything in the authority up to its last '@' char.
    fn user_info(url: &str) -> Option<Range<usize>> {
        let authority: Range<usize> = Self::authority(url);
        let at: usize = url[authority.clone()].rfind('@')?;
        Some(authority.start..authority.start + at + 1)
    }

    /// Gets the range of the authority in the `url`.
    ///
    /// - The authority starts after the scheme, its ':' char, & its slashes.
    /// - The authority ends at the next '/', '?', or '#' char.
    /// - A URL with no such scheme has no known shape, so the whole URL is the authority.
    fn authority(url: &str) -> Range<usize> {
        let Some(start) = Self::authority_start(url) else {
            return 0..url.len();
        };
        let len: usize = url[start..]
            .find(['/', '?', '#'])
            .unwrap_or(url.len() - start);
        start..start + len
    }

    /// Gets the index of the authority in the `url`, or `None` when no scheme leads to one.
    ///
    /// A '\\' char after the scheme counts as a slash, since lenient parsers read it as one.
    fn authority_start(url: &str) -> Option<usize> {
        let colon: usize = url.find(':')?;
        let after: &str = &url[colon + 1..];
        let slashes: usize = after.len() - after.trim_start_matches(['/', '\\']).len();
        let is_scheme: bool = !url[..colon].contains(['/', '\\', '?', '#', '@']);
        (is_scheme && slashes != 0).then_some(colon + 1 + slashes)
    }
}

impl InvalidUrlError {
    //! Deconstruction

    /// Converts the error back into the invalid URL string.
    #[must_use]
    pub fn into_url(self) -> String {
        self.url
    }
}

impl From<InvalidUrlError> for ParseError {
    fn from(error: InvalidUrlError) -> Self {
        error.error
    }
}

impl Debug for InvalidUrlError {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("InvalidUrlError")
            .field("error", &self.error)
            .field("url", &self.redacted_url())
            .finish()
    }
}

impl Display for InvalidUrlError {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Display::fmt(&self.error, f)
    }
}

impl core::error::Error for InvalidUrlError {}

#[cfg(test)]
mod tests {
    use crate::ParseError::InvalidPath;
    use crate::{InvalidUrlError, WebUrl};
    use std::borrow::Cow;

    #[test]
    fn redacted_url() {
        let test_cases: &[(&str, &str)] = &[
            // The user info is removed along with its '@' char.
            ("http://user:pass@host/", "http://host/"),
            ("http://user@host", "http://host"),
            ("http://:pass@host:80/p?q#f", "http://host:80/p?q#f"),
            ("HTTP://User:Pass@[::1]:80/", "HTTP://[::1]:80/"),
            ("http://@host/", "http://host/"),
            // The user info runs to the last '@' char of the authority.
            ("http://a@b:c@host/", "http://host/"),
            ("http://user:pass@ho st/p q", "http://ho st/p q"),
            // An '@' char after the authority is not user info.
            ("http://host/", "http://host/"),
            ("http://host/@user", "http://host/@user"),
            ("http://host/p?e=a@b.c#x@y", "http://host/p?e=a@b.c#x@y"),
            ("http://host?e=a@b.c", "http://host?e=a@b.c"),
            ("http://host#a@b", "http://host#a@b"),
            ("http://user:pass@host/@a?b@c", "http://host/@a?b@c"),
            // The slashes after the scheme are skipped, however many & whichever way they lean.
            ("http:/user:pass@host", "http:/host"),
            ("http:///user:pass@host/", "http:///host/"),
            ("http:\\\\user:pass@host/", "http:\\\\host/"),
            ("http://user:pa\\ss@host/", "http://host/"),
            // With no scheme before an authority, everything up to the last '@' char is removed.
            ("user:pass@host/path", "host/path"),
            ("//user:pass@host/", "host/"),
            ("http:user:pass@host", "host"),
            ("user:pass@host/r?u=http://x", "host/r?u=http://x"),
            ("user@host/a:/b", "host/a:/b"),
            // A URL with no '@' char is unchanged.
            ("", ""),
            ("not a url", "not a url"),
            ("http://", "http://"),
            (":", ":"),
        ];
        for (url, expected) in test_cases {
            let error: InvalidUrlError = InvalidUrlError::new(InvalidPath, url.to_string());
            let result: Cow<str> = error.redacted_url();
            assert_eq!(result, *expected, "url={}", url);

            // Only the debug output is redacted; the error still has the whole URL.
            assert_eq!(error.url(), *url, "url={}", url);
        }
    }

    #[test]
    fn debug() {
        let url: String = String::from("http://alice:hunter2@host/");
        let error: InvalidUrlError = WebUrl::try_from(url).unwrap_err();
        assert_eq!(
            format!("{:?}", error),
            "InvalidUrlError { error: UserInfoNotSupported, url: \"http://host/\" }"
        );
        assert_eq!(error.to_string(), "user info is not supported");

        // No printed form has the credentials: the display, the debug, or the pretty debug output.
        let printed: [String; 3] = [
            format!("{}", error),
            format!("{:?}", error),
            format!("{:#?}", error),
        ];
        for output in printed {
            assert!(!output.contains("hunter2"), "output={}", output);
            assert!(!output.contains("alice"), "output={}", output);
        }

        // The accessors still have the whole URL, so the caller can recover the original string.
        assert_eq!(error.url(), "http://alice:hunter2@host/");
        assert_eq!(error.into_url(), "http://alice:hunter2@host/");

        // A URL with no user info prints whole.
        let error: InvalidUrlError = WebUrl::try_from(String::from("http://")).unwrap_err();
        assert_eq!(
            format!("{:?}", error),
            "InvalidUrlError { error: InvalidHost, url: \"http://\" }"
        );
    }
}
