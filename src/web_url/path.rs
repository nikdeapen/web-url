use crate::parse::Octets;
use crate::web_url::Part;
use crate::{Path, WebUrl, parse};
use alloc::string::String;
use core::ops::Range;

impl WebUrl {
    //! Path

    /// Gets the path.
    pub const fn path(&self) -> Path<'_> {
        unsafe { Path::new_unchecked(self.path_str()) }
    }

    /// Gets the path string.
    ///
    /// This will be a valid path starting with a '/' in its canonical form.
    const fn path_str(&self) -> &str {
        let start: usize = self.offsets.port_end as usize;
        let end: usize = self.offsets.path_end as usize;
        self.url.as_str().split_at(end).0.split_at(start).1
    }
}

impl WebUrl {
    //! Path Mutation

    /// Sets the `path`.
    ///
    /// The path is written in its canonical form:
    /// - The dot-segments are removed.
    /// - The octet of an unreserved char is decoded & any other has uppercase hex digits.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn set_path(&mut self, path: Path) {
        let path: &str = path.as_str();
        let octets: Octets = Octets::of(path);
        let mut canonical: String = String::default();
        let insert: &str = Self::canonical_path(path, octets, &mut canonical);

        // The path is in its canonical form & its hex digits are made uppercase below.
        unsafe { self.splice_unchecked(Part::Path, insert) };

        // The letter case of the hex digits never changes the length, so it is set in place.
        if octets.has_lowercase {
            let path: Range<usize> = self.offsets.range(Part::Path);
            parse::make_octets_uppercase(&mut self.url[path]);
        }

        debug_assert!(self.is_consistent());
    }

    /// Sets the `path`, which is written in its canonical form.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_path(mut self, path: Path) -> Self {
        self.set_path(path);
        self
    }

    /// Gets the canonical form of the `path`, apart from the letter case of its hex digits.
    ///
    /// - Removing a dot-segment or decoding an octet always shortens the path.
    /// - A path already of its canonical length is returned without building a copy.
    /// - Any other path is written to the `out` string, which is returned.
    fn canonical_path<'a>(path: &'a str, octets: Octets, out: &'a mut String) -> &'a str {
        let canonical_len: usize = parse::canonical_path_len(path, octets);
        if canonical_len == path.len() {
            path
        } else {
            out.reserve_exact(canonical_len);
            parse::write_canonical_path(path, out);
            out.as_str()
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Path, WebUrl};
    use std::str::FromStr;

    #[test]
    fn path() {
        let url: WebUrl = WebUrl::from_str("https://example.com/the/path").unwrap();
        assert_eq!(url.path().as_str(), "/the/path");

        let url: WebUrl = WebUrl::from_str("https://example.com").unwrap();
        assert_eq!(url.path().as_str(), "/");
    }

    #[test]
    fn set_path() {
        // The path is normalized as it is set, so only a canonical path reaches the URL.
        let test_cases: &[(&str, &str, &str)] = &[
            ("http://host/old?q#f", "/new", "http://host/new?q#f"),
            ("http://host/old", "/", "http://host/"),
            ("http://host/", "/a/b", "http://host/a/b"),
            ("http://host/", "//", "http://host//"),
            ("http://host/", "/a/../b", "http://host/b"),
            ("http://host/", "/a/./b/", "http://host/a/b/"),
            ("http://host/", "/..", "http://host/"),
            ("http://host/", "/a/%2e%2e/b", "http://host/b"),
            ("http://host/", "/a/%2E", "http://host/a/"),
            // The percent-encoding is normalized as the path is set.
            ("http://host/", "/%7Euser/%41", "http://host/~user/A"),
            ("http://host/", "/a%2fb", "http://host/a%2Fb"),
            ("http://host/", "/a%2Fb%20c", "http://host/a%2Fb%20c"),
            (
                "http://host/old?%7E#%2F",
                "/a%2fb/%2e%2e/%63%2f",
                "http://host/c%2F?%7E#%2F",
            ),
            ("http://host:8080/old?q", "/new", "http://host:8080/new?q"),
        ];
        for (input, path, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            url.set_path(Path::try_from(*path).unwrap());
            assert_eq!(url.as_str(), *expected, "input={} path={}", input, path);
        }
    }

    #[test]
    fn with_path() {
        let url: WebUrl = WebUrl::from_str("https://example.com/old")
            .unwrap()
            .with_path(Path::try_from("/new").unwrap());
        assert_eq!(url.as_str(), "https://example.com/new");
    }
}
