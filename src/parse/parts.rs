use crate::Error::UrlTooLong;
use crate::parse::{PathPlus, PrePath, write_canonical_path};
use crate::web_url::Offsets;
use crate::{Error, WebUrl};
use alloc::string::String;

/// The validated parts of a web-based URL.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) struct Parts {
    /// The parsing data before the path.
    pub(crate) pre_path: PrePath,

    /// The parsing data from the path to the end.
    pub(crate) path_plus: PathPlus,

    /// Set when the URL has no explicit path & a '/' must be inserted after the authority.
    pub(crate) needs_slash: bool,

    /// Set when the host is an IP address that must be rewritten in its canonical form.
    pub(crate) needs_host_rewrite: bool,
}

impl Parts {
    //! Construction

    /// Parses & validates the web-based URL `s` without allocating.
    ///
    /// - The URL is **not** required to have an explicit path.
    /// - When it does not, `needs_slash` will be set on the returned parts.
    /// - The normalized URL has the '/' there, which an in-place build inserts at `slash_index()`.
    pub(crate) fn parse(s: &str) -> Result<Self, Error> {
        let pre_path: PrePath = PrePath::parse(s)?;

        // The authority ends at a '/', '?', or '#' char, or at the end of the URL.
        // Only a '/' starts an explicit path, since the others imply the path is a single '/'.
        let after_authority: &str = &s[pre_path.len()..];
        let needs_slash: bool = !after_authority.starts_with('/');
        let path_plus: PathPlus = if needs_slash {
            PathPlus::parse_query_plus(after_authority)?
        } else {
            PathPlus::parse(after_authority)?
        };

        let parts: Self = Self {
            pre_path,
            path_plus,
            needs_slash,
            needs_host_rewrite: pre_path.needs_host_rewrite(s),
        };
        parts.check_len(s.len())
    }

    /// Checks that the normalized URL for a parsed URL of `len` chars fits [WebUrl::MAX_LEN].
    ///
    /// - The normalized length is checked, since that is the URL that is stored.
    /// - It is checked before anything is built, so a URL that is too long is never modified.
    ///
    /// # Errors
    /// - [Error::UrlTooLong] if the normalized URL is longer than [WebUrl::MAX_LEN].
    #[allow(clippy::absurd_extreme_comparisons)]
    const fn check_len(self, len: usize) -> Result<Self, Error> {
        // On a 32-bit target the limit is `usize::MAX`, so no length is over it there.
        if self.normalized_len(len) > WebUrl::MAX_LEN {
            Err(UrlTooLong)
        } else {
            Ok(self)
        }
    }
}

impl Parts {
    //! Properties

    /// Checks if the port must be rewritten to normalize the URL.
    ///
    /// This is set when the parsed port was empty or had leading zeros.
    const fn needs_port_rewrite(self) -> bool {
        self.pre_path.port_len != self.pre_path.canonical_port_len()
    }

    /// Checks if the path must be rewritten to normalize the URL.
    ///
    /// This is set when the parsed path has a dot-segment or the octet of an unreserved char.
    /// Removing a dot-segment or decoding an octet always shortens the path.
    const fn needs_path_rewrite(self) -> bool {
        self.path_plus.path_len != self.path_plus.canonical_path_len
    }

    /// Checks if the host, port, or path must be rewritten to normalize the URL.
    ///
    /// A rewrite changes the length of the URL before the query, so it isn't normalized in place.
    pub(crate) const fn needs_rewrite(self) -> bool {
        self.needs_host_rewrite || self.needs_port_rewrite() || self.needs_path_rewrite()
    }

    /// Checks if the parsed URL string is already normalized, ignoring the letter case.
    ///
    /// - The letter case is excluded since it is normalized in place & never changes the length.
    /// - This includes the hex digits of the percent-encoded octets.
    pub(crate) const fn is_normalized(self) -> bool {
        !self.needs_slash && !self.needs_rewrite()
    }

    /// Gets the length of the normalized URL string for a parsed URL of `len` chars.
    pub(crate) const fn normalized_len(self, len: usize) -> usize {
        // The canonical path is never longer than the parsed path.
        // It only drops dot-segments & decodes octets.
        let dropped: usize = self.path_plus.path_len - self.path_plus.canonical_path_len;

        ((len - self.pre_path.len()) - dropped)
            + self.pre_path.canonical_len()
            + (self.needs_slash as usize)
    }

    /// Gets the index the '/' must be inserted at. (only meaningful when `needs_slash` is set)
    ///
    /// - This is an index into the parsed URL.
    /// - So it is only valid when neither the host nor the port is rewritten.
    pub(crate) const fn slash_index(self) -> usize {
        self.pre_path.len()
    }

    /// Gets the offsets of the normalized URL.
    ///
    /// The normalized URL never exceeds [WebUrl::MAX_LEN] since `parse` checks it.
    /// So every offset fits a `u32`.
    pub(crate) const fn offsets(self) -> Offsets {
        // The canonical lengths are used since the offsets are into the normalized URL.
        // An IP address host may be shorter or longer there & the port & path may be shorter.
        let port_end: usize = self.pre_path.canonical_len();
        let path_end: usize = port_end + self.path_plus.canonical_path_len;
        Offsets {
            scheme_len: self.pre_path.scheme_len as u32,
            host_end: self.pre_path.canonical_host_end() as u32,
            port_end: port_end as u32,
            path_end: path_end as u32,
            query_end: (path_end + self.path_plus.query_len) as u32,
        }
    }
}

/// Writes the normalized URL for the parsed URL `s` to `url`, apart from its letter case.
///
/// - The `parts` must have been parsed from `s`.
/// - The scheme & a domain host are made lowercase in place once the URL string is built.
/// - The hex digits of the percent-encoded octets are made uppercase in the same way.
pub(crate) fn write_normalized(s: &str, parts: Parts, url: &mut String) {
    parts.pre_path.write_normalized(s, url);

    let after_authority: &str = &s[parts.pre_path.len()..];
    if parts.needs_slash {
        // The URL has no explicit path, so the implied '/' precedes the query & fragment.
        url.push('/');
        url.push_str(after_authority);
    } else {
        let (path, path_plus) = after_authority.split_at(parts.path_plus.path_len);
        write_canonical_path(path, url);
        url.push_str(path_plus);
    }
}

#[cfg(test)]
mod tests {
    use crate::Error::{InvalidHost, InvalidPath, InvalidQuery, InvalidScheme, UrlTooLong};
    use crate::parse::{Parts, write_normalized};
    use crate::web_url::Offsets;
    use crate::{Error, WebUrl};
    use std::string::String;

    /// The summary of the parsed parts. `(needs_slash, slash_index, path_len, query_len)`
    type Summary = (bool, usize, usize, usize);

    /// The summary of the offsets. `(scheme_len, host_end, port_end, path_end, query_end)`
    type OffsetsSummary = (u32, u32, u32, u32, u32);

    fn parts_of(s: &str) -> Result<Summary, Error> {
        Parts::parse(s).map(|p: Parts| {
            (
                p.needs_slash,
                p.slash_index(),
                p.path_plus.path_len,
                p.path_plus.query_len,
            )
        })
    }

    #[test]
    fn parts() {
        let test_cases: &[(&str, Result<Summary, Error>)] = &[
            ("http://host", Ok((true, 11, 1, 0))),
            ("http://host/", Ok((false, 11, 1, 0))),
            ("http://host/p", Ok((false, 11, 2, 0))),
            ("http://host?q", Ok((true, 11, 1, 2))),
            ("http://host#f", Ok((true, 11, 1, 0))),
            ("http://host?q#f", Ok((true, 11, 1, 2))),
            ("http://host:80", Ok((true, 14, 1, 0))),
            ("http://host:80?q", Ok((true, 14, 1, 2))),
            ("http://host:80/p?q", Ok((false, 14, 2, 2))),
            ("http://[::1]?q", Ok((true, 12, 1, 2))),
            ("http://[::1]:80#f", Ok((true, 15, 1, 0))),
            ("no-scheme", Err(InvalidScheme)),
            ("http://ho!st?q", Err(InvalidHost)),
            ("http://host/p q", Err(InvalidPath)),
            ("http://host?q q", Err(InvalidQuery)),
        ];
        for (url, expected) in test_cases {
            let result: Result<Summary, Error> = parts_of(url);
            assert_eq!(result, *expected, "url={}", url);
        }
    }

    #[test]
    fn normalized() {
        let test_cases: &[(&str, &str)] = &[
            ("http://host/p?q#f", "http://host/p?q#f"),
            ("http://host", "http://host/"),
            ("http://host?q#f", "http://host/?q#f"),
            ("http://host:0080/p", "http://host:80/p"),
            ("http://host:/p?q", "http://host/p?q"),
            (
                "http://[0:0:0:0:0:0:0:1]:0080/a/../b?q#f",
                "http://[::1]:80/b?q#f",
            ),
            // The scheme & a domain host keep their letter case; an IP host is written canonically.
            ("HTTP://HOST/P", "HTTP://HOST/P"),
            // The octet of an unreserved char is decoded in the path; any other keeps its case.
            ("http://host/%7euser/%41", "http://host/~user/A"),
            ("http://host/a%2fb/%c3%A9", "http://host/a%2fb/%c3%A9"),
            (
                "http://host/%7e%2f?%7e%2f#%7e%2f",
                "http://host/~%2f?%7e%2f#%7e%2f",
            ),
            ("http://[::FFFF:1.2.3.4]/", "http://[::ffff:1.2.3.4]/"),
        ];
        for (input, expected) in test_cases {
            let parts: Parts = Parts::parse(input).unwrap();

            let mut result: String = String::default();
            write_normalized(input, parts, &mut result);
            assert_eq!(result, *expected, "input={}", input);

            // The length must match what is written exactly; it sizes the URL allocation.
            assert_eq!(
                parts.normalized_len(input.len()),
                result.len(),
                "input={}",
                input
            );

            // A URL is written back unchanged, ignoring the case, exactly when it is normalized.
            assert_eq!(
                parts.is_normalized(),
                input.eq_ignore_ascii_case(&result),
                "input={}",
                input
            );
        }
    }

    #[test]
    fn offsets() {
        // The offsets are into the normalized URL, so they follow the rewritten host, port, & path.
        let test_cases: &[(&str, OffsetsSummary)] = &[
            ("http://host/p?q#f", (4, 11, 11, 13, 15)),
            ("http://host", (4, 11, 11, 12, 12)),
            ("http://host:0080/a/../b?q", (4, 11, 14, 16, 18)),
            ("http://host/%7Ea/%2e%2e/%62%2f?q", (4, 11, 11, 16, 18)),
            ("HTTP://[0:0:0:0:0:0:0:1]:80#f", (4, 12, 15, 16, 16)),
            ("s://127.0.0.1:/?", (1, 13, 13, 14, 15)),
        ];
        for (input, expected) in test_cases {
            let offsets: Offsets = Parts::parse(input).unwrap().offsets();
            let result: OffsetsSummary = (
                offsets.scheme_len,
                offsets.host_end,
                offsets.port_end,
                offsets.path_end,
                offsets.query_end,
            );
            assert_eq!(result, *expected, "input={}", input);
        }
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn check_len() {
        // The normalized length is checked, so an implied '/' counts toward it.
        let test_cases: &[(&str, usize, Result<(), Error>)] = &[
            ("http://host/", WebUrl::MAX_LEN, Ok(())),
            ("http://host/", WebUrl::MAX_LEN + 1, Err(UrlTooLong)),
            ("http://host", WebUrl::MAX_LEN - 1, Ok(())),
            ("http://host", WebUrl::MAX_LEN, Err(UrlTooLong)),
        ];
        for (url, len, expected) in test_cases {
            let parts: Parts = Parts::parse(url).unwrap();
            let result: Result<(), Error> = parts.check_len(*len).map(|_| ());
            assert_eq!(result, *expected, "url={} len={}", url, len);
        }
    }
}
