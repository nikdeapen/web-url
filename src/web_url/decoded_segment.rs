use crate::Error::InvalidPathSegment;
use crate::web_url::Part;
use crate::{Error, ValueError, WebUrl, percent_encoded_len, push_percent_encoded};

impl WebUrl {
    //! Decoded Path Segment Mutation
    //!
    //! - The decoded `segment` is percent-encoded as it is written to the URL.
    //! - Every char but the RFC 3986 unreserved chars is encoded, so a '/' char becomes `%2F`.

    /// Adds the decoded `segment` to the end of the path.
    ///
    /// - A path that ends with a '/' has an empty last segment, which the `segment` replaces.
    /// - Any other path gets a '/' before the `segment`, so an empty `segment` adds a trailing '/'.
    ///
    /// # Errors
    /// - [Error::InvalidPathSegment] if the `segment` is `.` or `..`.
    ///
    /// A dot-segment cannot be escaped, since its `%2e` spelling is still a dot-segment.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn add_decoded_segment(&mut self, segment: &str) -> Result<(), Error> {
        if matches!(segment, "." | "..") {
            return Err(InvalidPathSegment);
        }

        let needs_slash: bool = !self.path().as_str().ends_with('/');
        let added: usize = percent_encoded_len(segment).saturating_add(needs_slash as usize);
        // The encoded segment is `added` bytes & is not a dot-segment, so the path stays canonical.
        unsafe {
            self.append_to_unchecked(Part::Path, added, |url| {
                if needs_slash {
                    url.push('/');
                }
                push_percent_encoded(url, segment);
            })
        };

        debug_assert!(self.is_consistent());
        Ok(())
    }

    /// Adds the decoded `segment` to the end of the path.
    ///
    /// # Errors
    /// - [Error::InvalidPathSegment] if the `segment` is `.` or `..`.
    ///
    /// The error holds the URL, which is unchanged.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_decoded_segment(mut self, segment: &str) -> Result<Self, ValueError<Self>> {
        match self.add_decoded_segment(segment) {
            Ok(()) => Ok(self),
            Err(error) => Err(ValueError::new(self, error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Error::InvalidPathSegment;
    use crate::{Error, ValueError, WebUrl};
    use std::borrow::Cow;
    use std::str::FromStr;

    #[test]
    fn add_decoded_segment() {
        let test_cases: &[(&str, &str, &str)] = &[
            ("https://host/a", "b", "https://host/a/b"),
            ("https://host/a/b", "c", "https://host/a/b/c"),
            ("https://host/a?q#f", "b", "https://host/a/b?q#f"),
            ("https://host/a?q", "b", "https://host/a/b?q"),
            ("https://host/a#f", "b", "https://host/a/b#f"),
            ("https://host:8080/a", "b", "https://host:8080/a/b"),
            // A path that ends with a '/' has an empty last segment, which the segment replaces.
            ("https://host", "a", "https://host/a"),
            ("https://host/", "a", "https://host/a"),
            ("https://host/?q#f", "a", "https://host/a?q#f"),
            ("https://host/a/", "b", "https://host/a/b"),
            ("https://host//", "a", "https://host//a"),
            // An empty segment adds a trailing '/' to a path without one.
            ("https://host/a", "", "https://host/a/"),
            ("https://host/a?q", "", "https://host/a/?q"),
            ("https://host/a/", "", "https://host/a/"),
            ("https://host/", "", "https://host/"),
            // Every char but the unreserved chars is encoded.
            ("https://host/", "my files", "https://host/my%20files"),
            ("https://host/a", "~b-c_d.e", "https://host/a/~b-c_d.e"),
            ("https://host/a", "b+c", "https://host/a/b%2Bc"),
            ("https://host/a", "caf\u{e9}", "https://host/a/caf%C3%A9"),
            // The chars that would end the segment or the path are encoded.
            ("https://host/a", "b/c", "https://host/a/b%2Fc"),
            ("https://host/a#f", "?#", "https://host/a/%3F%23#f"),
            // The text is decoded text, so a '%' char is encoded rather than read as an octet.
            ("https://host/a", "100%", "https://host/a/100%25"),
            ("https://host/a", "%2e%2e", "https://host/a/%252e%252e"),
            // Only a whole segment is a dot-segment.
            ("https://host/a", "...", "https://host/a/..."),
            ("https://host/a", ".b", "https://host/a/.b"),
            ("https://host/a", "b..", "https://host/a/b.."),
            ("https://host/a", "./", "https://host/a/.%2F"),
        ];
        for (input, segment, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            let result: Result<(), Error> = url.add_decoded_segment(segment);
            assert_eq!(result, Ok(()), "input={} segment={}", input, segment);
            assert_eq!(
                url.as_str(),
                *expected,
                "input={} segment={}",
                input,
                segment
            );

            // The added segment is the last one & decodes back to the text.
            let last: Cow<str> = url.path().decoded_segments().next_back().unwrap().unwrap();
            assert_eq!(last, *segment, "input={} segment={}", input, segment);
        }
    }

    #[test]
    fn add_decoded_segment_dot() {
        // A dot-segment is refused & the URL is left as it is.
        let test_cases: &[(&str, &str)] = &[
            ("https://host/", "."),
            ("https://host/", ".."),
            ("https://host/a/b", "."),
            ("https://host/a/b", ".."),
            ("https://host/a/b/?q#f", ".."),
        ];
        for (input, segment) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            let result: Result<(), Error> = url.add_decoded_segment(segment);
            assert_eq!(result, Err(InvalidPathSegment), "input={}", input);
            assert_eq!(url.as_str(), *input, "input={} segment={}", input, segment);
        }
    }

    #[test]
    fn with_decoded_segment() {
        let url: WebUrl = WebUrl::from_str("https://example.com/files/?v=1")
            .unwrap()
            .with_decoded_segment("my docs")
            .unwrap()
            .with_decoded_segment("a/b.txt")
            .unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.com/files/my%20docs/a%2Fb.txt?v=1"
        );

        // The error holds the unchanged URL.
        let error: ValueError<WebUrl> = url.clone().with_decoded_segment("..").unwrap_err();
        assert_eq!(error.error(), InvalidPathSegment);
        assert_eq!(error.into_value(), url);
    }
}
