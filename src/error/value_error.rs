use crate::{Error, WebUrl};
use alloc::borrow::Cow;
use alloc::string::String;
use core::fmt::{Debug, Display, Formatter};
use core::ops::Range;

/// An error parsing or changing a web-based URL that preserves the owned `value`.
///
/// - The `value` is the URL string that failed to parse, or the [WebUrl] that failed to change.
/// - The debug output of a URL string has no user info, which often holds credentials.
/// - The user info is found by the shape of the URL, like a lenient parser finds it.
/// - The `value` & `into_value` fns still have the whole URL string.
///
/// # Examples
/// ```
/// use web_url::{Error, ValueError, WebUrl};
///
/// let text: String = String::from("https://example.com/a b");
/// let error: ValueError<String> = WebUrl::try_from(text).unwrap_err();
/// assert_eq!(error.error(), Error::InvalidPath);
/// assert_eq!(error.into_value(), "https://example.com/a b");
/// ```
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub struct ValueError<T> {
    value: T,
    error: Error,
}

impl<T> ValueError<T> {
    //! Construction

    /// Creates a new [ValueError].
    pub(crate) const fn new(value: T, error: Error) -> Self {
        Self { value, error }
    }
}

impl<T> ValueError<T> {
    //! Properties

    /// Gets the value that failed to parse or change.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// Gets the error.
    #[must_use]
    pub const fn error(&self) -> Error {
        self.error
    }
}

impl<T> ValueError<T> {
    //! Deconstruction

    /// Converts the error back into the value.
    #[must_use]
    pub fn into_value(self) -> T {
        self.value
    }
}

impl<T> From<ValueError<T>> for Error {
    fn from(error: ValueError<T>) -> Self {
        error.error
    }
}

impl ValueError<String> {
    //! Redaction
    //!
    //! The URL is invalid, so the user info is found by its shape rather than by parsing.

    /// Gets the URL string without its user info.
    fn redacted_value(&self) -> Cow<'_, str> {
        let url: &str = self.value.as_str();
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
    /// - A '\\' char after the scheme counts as a slash, since lenient parsers read it as one.
    /// - A tab or newline among the slashes is skipped, since lenient parsers remove them first.
    fn authority_start(url: &str) -> Option<usize> {
        let colon: usize = url.find(':')?;
        let after: &str = &url[colon + 1..];
        let slashes: usize = after.len() - after.trim_start_matches(Self::is_slash).len();
        let is_scheme: bool = !url[..colon].contains(['/', '\\', '?', '#', '@']);
        (is_scheme && slashes != 0).then_some(colon + 1 + slashes)
    }

    /// Checks if the char `c` is read as a slash, or is skipped among the slashes.
    fn is_slash(c: char) -> bool {
        matches!(c, '/' | '\\' | '\t' | '\n' | '\r')
    }
}

/// The debug output of a URL string never shows its user info.
impl Debug for ValueError<String> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ValueError")
            .field("value", &self.redacted_value())
            .field("error", &self.error)
            .finish()
    }
}

/// A [WebUrl] never holds user info, so its debug output is whole.
impl Debug for ValueError<WebUrl> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ValueError")
            .field("value", &self.value)
            .field("error", &self.error)
            .finish()
    }
}

impl<T> Display for ValueError<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Display::fmt(&self.error, f)
    }
}

impl<T> core::error::Error for ValueError<T> where Self: Debug {}

#[cfg(test)]
mod tests {
    use crate::Error::InvalidPath;
    use crate::{Error, ValueError, WebUrl};
    use std::borrow::Cow;
    use std::boxed::Box;
    use std::format;
    use std::string::{String, ToString};

    #[test]
    fn redacted_value() {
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
            // A tab or newline among the slashes is skipped, since lenient parsers remove them.
            ("http://\t/user:pass@host/", "http://\t/host/"),
            ("http:/\n/user:pass@host/", "http:/\n/host/"),
            ("http:\r\n//user:pass@host/", "http:\r\n//host/"),
            ("foo:/\t/user:pass@host/", "foo:/\t/host/"),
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
            let error: ValueError<String> = ValueError::new(url.to_string(), InvalidPath);
            let result: Cow<str> = error.redacted_value();
            assert_eq!(result, *expected, "url={}", url);

            // Only the debug output is redacted; the error still has the whole URL.
            assert_eq!(error.value(), *url, "url={}", url);
        }
    }

    #[test]
    fn debug() {
        let url: String = String::from("http://alice:hunter2@host/");
        let error: ValueError<String> = WebUrl::try_from(url).unwrap_err();
        assert_eq!(
            format!("{:?}", error),
            "ValueError { value: \"http://host/\", error: UserInfoNotSupported }"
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
        assert_eq!(error.value(), "http://alice:hunter2@host/");
        assert_eq!(error.into_value(), "http://alice:hunter2@host/");

        // A URL with no user info prints whole.
        let error: ValueError<String> = WebUrl::try_from(String::from("http://")).unwrap_err();
        assert_eq!(
            format!("{:?}", error),
            "ValueError { value: \"http://\", error: InvalidHost }"
        );
    }

    #[test]
    fn debug_web_url() {
        // A URL never holds user info, so the URL of a failed change is printed whole.
        let url: WebUrl = WebUrl::try_from("http://host/a?q").unwrap();
        let error: ValueError<WebUrl> = url.with_decoded_segment("..").unwrap_err();
        assert_eq!(
            format!("{:?}", error),
            "ValueError { value: \"http://host/a?q\", error: InvalidPathSegment }"
        );
        assert!(format!("{:#?}", error).contains("InvalidPathSegment"));

        let error: Box<dyn std::error::Error> = Box::new(error);
        assert_eq!(error.to_string(), "invalid path segment");
    }

    #[test]
    fn std_error() {
        let error: ValueError<String> = WebUrl::try_from(String::from("http://")).unwrap_err();
        let error: Box<dyn std::error::Error> = Box::new(error);
        assert_eq!(error.to_string(), "invalid host");
        assert!(error.source().is_none());
    }

    #[test]
    fn question_mark() {
        fn parse(text: &str) -> Result<WebUrl, Error> {
            Ok(WebUrl::try_from(String::from(text))?)
        }

        assert_eq!(parse("http://host").unwrap().as_str(), "http://host/");
        assert_eq!(parse("http://"), Err(Error::InvalidHost));
    }
}
