use crate::parse::{CanonicalHost, Parts, PrePath};
use crate::web_url::{Offsets, Part};
use address::IPAddress;
use alloc::string::String;
use core::ops::Range;

/// A web-based URL.
///
/// # Format
/// All web-based URLs will be in the format: `scheme://host:port/path?query#fragment`.
/// This is a subset of [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-3).
///
/// - The `port`, `query`, & `fragment` are all optional.
/// - The `path` will not be empty & will always start with a '/'.
/// - The URL will never have user info, like the `user:pass@` of `https://user:pass@host/`.
/// - The user info can be split off with [WebUrl::parse_with_user_info].
///
/// # Examples
/// ```
/// use std::str::FromStr;
/// use web_url::{Scheme, WebUrl};
///
/// let url: WebUrl = WebUrl::from_str("HTTPS://Example.com:443/a/./b?q=1#f").unwrap();
/// assert_eq!(url.as_str(), "https://example.com:443/a/b?q=1#f");
/// assert_eq!(url.scheme(), Scheme::HTTPS);
/// assert_eq!(url.host_str(), "example.com");
/// assert_eq!(url.port(), Some(443));
/// assert_eq!(url.path().as_str(), "/a/b");
///
/// let url: WebUrl = url.without_default_port().with_fragment(None);
/// assert_eq!(url.as_str(), "https://example.com/a/b?q=1");
/// ```
///
/// # Note
/// - Equality, ordering, hashing, & `Borrow<str>` all use the normalized URL string.
/// - So a URL parsed from `http://host` is found in a set with the `str` key `http://host/`.
#[must_use]
#[derive(Clone)]
pub struct WebUrl {
    pub(in crate::web_url) url: String,
    pub(in crate::web_url) offsets: Offsets,
    pub(in crate::web_url) ip: Option<IPAddress>,
    pub(in crate::web_url) port: Option<u16>,
}

impl WebUrl {
    //! Limits

    /// The maximum length of a URL string.
    pub const MAX_LEN: usize = u32::MAX as usize;

    /// Ensures the URL `len` is valid.
    ///
    /// # Panics
    /// Panics if the `len` is greater than `Self::MAX_LEN`.
    #[allow(clippy::absurd_extreme_comparisons)]
    pub(in crate::web_url) fn check_len(len: usize) {
        // On a 32-bit target the limit is `usize::MAX`, so no length is over it there.
        assert!(
            len <= Self::MAX_LEN,
            "a web-url with '{}' bytes is longer than the max of '{}' bytes",
            len,
            Self::MAX_LEN
        );
    }
}

impl WebUrl {
    //! Construction

    /// Creates a new web-based URL.
    ///
    /// # Safety
    /// The `url` must be a normalized web-based URL & every other parameter must describe it:
    /// - The `url` parses & is already normalized.
    /// - The scheme & host are lowercase & an IP address host is in its canonical form.
    /// - The path is present, starts with a '/', & is in its canonical form.
    /// - An empty port is absent along with its ':' & a port has no leading zeros.
    /// - The hex digits of every percent-encoded octet are uppercase.
    /// - The `offsets` are the ones the parser finds for the `url`.
    /// - The `ip` is the parsed host when the host is an IP address & `None` when it is a domain.
    /// - The `port` is the parsed port.
    pub(crate) unsafe fn new_unchecked(
        url: String,
        offsets: Offsets,
        ip: Option<IPAddress>,
        port: Option<u16>,
    ) -> Self {
        let url: Self = Self {
            url,
            offsets,
            ip,
            port,
        };

        debug_assert!(
            url.is_consistent(),
            "web-url: WebUrl::new_unchecked was called with a URL that is not normalized or with \
             offsets that do not describe it. The URL was {:?} with offsets={:?} ip={:?} \
             port={:?}.",
            url.url,
            offsets,
            ip,
            port
        );

        url
    }
}

impl WebUrl {
    //! Consistency

    /// Checks that the URL string is normalized & that every offset describes it.
    ///
    /// - This is the `new_unchecked` contract.
    /// - It re-parses the URL, so it is only used in `debug_assert`s.
    pub(in crate::web_url) fn is_consistent(&self) -> bool {
        // The parser is the oracle for the URL string & its offsets.
        match Parts::parse(self.url.as_str()) {
            Ok(parts) => self.is_normalized_str(parts) && self.has_offsets_of(parts),
            Err(_) => false,
        }
    }

    /// Checks that the URL string, which was parsed into the `parts`, is normalized.
    ///
    /// - It must need no further normalization.
    /// - It must be lowercase through the host & the hex digits of its octets must be uppercase.
    fn is_normalized_str(&self, parts: Parts) -> bool {
        let host_end: usize = parts.pre_path.host_end();
        parts.is_normalized()
            && !parts.path_plus.has_lowercase_octet
            && !self.url[..host_end].bytes().any(|c| c.is_ascii_uppercase())
    }

    /// Checks that every offset & value matches what the parser found in the `parts`.
    ///
    /// The offsets need no bounds checks, since they are only compared here & never used to slice.
    fn has_offsets_of(&self, parts: Parts) -> bool {
        let pre_path: PrePath = parts.pre_path;
        self.offsets == parts.offsets()
            && self.ip == pre_path.ip.as_ref().map(CanonicalHost::ip)
            && self.port == pre_path.port
    }
}

impl WebUrl {
    //! Splicing
    //!
    //! The getters trust the URL string, so the text written here must keep it normalized.

    /// Replaces the `part` of the URL string with the `insert`, shifting the parts after it.
    ///
    /// # Safety
    /// - The `insert` must keep the URL normalized, apart from the hex digits of its octets.
    /// - The caller must make those hex digits uppercase when the `insert` may have an octet.
    /// - The caller must set the `ip` & `port` fields to match a new host or port.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub(in crate::web_url) unsafe fn splice_unchecked(&mut self, part: Part, insert: &str) {
        let range: Range<usize> = self.offsets.range(part);
        Self::check_len((self.url.len() - range.len()) + insert.len());
        self.url.replace_range(range, insert);
        self.offsets.resize(part, insert.len());
    }

    /// Appends the `len` bytes that `write` writes to the end of the `part` & gets their index.
    ///
    /// The parts after the `part` are shifted.
    ///
    /// # Safety
    /// - The `write` fn must append exactly `len` bytes.
    /// - The written text must keep the URL normalized, apart from the hex digits of its octets.
    /// - The caller must make those hex digits uppercase when the text may have an octet.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub(in crate::web_url) unsafe fn append_to_unchecked<W>(
        &mut self,
        part: Part,
        len: usize,
        write: W,
    ) -> usize
    where
        W: FnOnce(&mut String),
    {
        let old_len: usize = self.url.len();
        Self::check_len(old_len.saturating_add(len));

        let range: Range<usize> = self.offsets.range(part);
        if range.end == old_len {
            // Nothing follows the `part`, so the text is written in place without building a copy.
            self.url.reserve(len);
            write(&mut self.url);
        } else {
            let mut insert: String = String::with_capacity(len);
            write(&mut insert);
            self.url.insert_str(range.end, insert.as_str());
        }
        debug_assert!(self.url.len() == old_len + len);

        self.offsets.resize(part, range.len() + len);
        range.end
    }
}

impl WebUrl {
    //! Properties

    /// Gets the URL string.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.url.as_str()
    }

    /// Gets the length.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.url.len()
    }

    /// Checks if the URL is empty. (always false)
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }
}

impl AsRef<str> for WebUrl {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl WebUrl {
    //! Deconstruction

    /// Converts the URL into its string.
    #[must_use]
    pub fn into_string(self) -> String {
        self.url
    }
}

impl From<WebUrl> for String {
    fn from(url: WebUrl) -> Self {
        url.into_string()
    }
}

#[cfg(test)]
mod tests {
    use crate::WebUrl;
    use address::IPv4Address;
    use std::str::FromStr;
    use std::string::String;

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn check_len() {
        WebUrl::check_len(WebUrl::MAX_LEN);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    #[should_panic(expected = "is longer than the max")]
    fn check_len_too_long() {
        WebUrl::check_len(WebUrl::MAX_LEN + 1);
    }

    #[test]
    fn is_consistent() {
        // Each URL is the valid URL with one wrong char or field.
        // The changed chars keep the length, so the offsets still line up.
        let valid: WebUrl = WebUrl::from_str("http://host:80/a%2F?%2F#%2F").unwrap();
        assert!(valid.is_consistent());

        type Change = fn(&mut WebUrl);
        let test_cases: &[(&str, Change)] = &[
            ("uppercase scheme", |url| url.url.replace_range(..4, "HTTP")),
            ("uppercase host", |url| url.url.replace_range(7..11, "HOST")),
            ("invalid host", |url| url.url.replace_range(7..11, "ho t")),
            ("leading zero", |url| url.url.replace_range(12..14, "08")),
            ("empty port", |url| url.url.replace_range(7..14, "hostxx:")),
            ("dot-segment", |url| url.url.replace_range(14..19, "/a/..")),
            ("octet of a", |url| url.url.replace_range(14..19, "/%41b")),
            ("path octet", |url| url.url.replace_range(16..19, "%2f")),
            ("query octet", |url| url.url.replace_range(20..23, "%2f")),
            ("fragment octet", |url| url.url.replace_range(24..27, "%2f")),
            ("offset", |url| url.offsets.path_end -= 1),
            ("ip", |url| url.ip = Some(IPv4Address::LOCALHOST.to_ip())),
            ("no port", |url| url.port = None),
            ("other port", |url| url.port = Some(81)),
        ];
        for (case, change) in test_cases {
            let mut url: WebUrl = valid.clone();
            change(&mut url);
            assert!(!url.is_consistent(), "case={} url={}", case, url.url);
        }
    }

    #[test]
    fn properties() {
        let url: WebUrl = WebUrl::from_str("https://example.com/p?q#f").unwrap();
        assert_eq!(url.as_str(), "https://example.com/p?q#f");
        assert_eq!(url.as_ref(), "https://example.com/p?q#f");
        assert_eq!(url.len(), "https://example.com/p?q#f".len());
        assert!(!url.is_empty());
    }

    #[test]
    fn deconstruction() {
        let url: WebUrl = WebUrl::from_str("https://example.com/p?q#f").unwrap();
        let url: String = url.into_string();
        assert_eq!(url, "https://example.com/p?q#f");

        // The string is already normalized, so the round trip reuses it.
        let buffer: *const u8 = url.as_ptr();
        let url: WebUrl = WebUrl::try_from(url).unwrap();
        assert_eq!(url.as_str().as_ptr(), buffer);
        assert_eq!(String::from(url), "https://example.com/p?q#f");
    }
}
