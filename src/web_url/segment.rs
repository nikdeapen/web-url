use crate::Error::InvalidPathSegment;
use crate::parse::DotSegment;
use crate::web_url::Part;
use crate::{Error, ValueError, WebUrl, parse};

impl WebUrl {
    //! Path Segment Mutation
    //!
    //! The `segment` is percent-encoded, so it is normalized like a segment of a parsed path.

    /// Adds the `segment` to the end of the path.
    ///
    /// - A path that ends with a '/' has an empty last segment, which the `segment` replaces.
    /// - Any other path gets a '/' before the `segment`, so an empty `segment` adds a trailing '/'.
    /// - The octet of an unreserved char is decoded & any other has its hex digits made uppercase.
    ///
    /// # Errors
    /// - [Error::InvalidPathSegment] if the `segment` has a char that is not valid, like a '/'.
    /// - [Error::InvalidPathSegment] if the `segment` is a dot-segment, like `.`, `..`, or `%2e`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn add_segment(&mut self, segment: &str) -> Result<(), Error> {
        Self::check_segment(segment)?;

        let needs_slash: bool = !self.path().as_str().ends_with('/');
        let added: usize = parse::decoded_unreserved_len(segment) + (needs_slash as usize);
        // The segment is written in its canonical form & its hex digits are made uppercase below.
        let at: usize = unsafe {
            self.append_to_unchecked(Part::Path, added, |url| {
                if needs_slash {
                    url.push('/');
                }
                parse::write_decoded_unreserved(segment, url);
            })
        };
        parse::make_octets_uppercase(&mut self.url[at..at + added]);

        debug_assert!(self.is_consistent());
        Ok(())
    }

    /// Adds the `segment` to the end of the path.
    ///
    /// # Errors
    /// - [Error::InvalidPathSegment] if the `segment` has a char that is not valid, like a '/'.
    /// - [Error::InvalidPathSegment] if the `segment` is a dot-segment, like `.`, `..`, or `%2e`.
    ///
    /// The error holds the URL, which is unchanged.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_segment(mut self, segment: &str) -> Result<Self, ValueError<Self>> {
        match self.add_segment(segment) {
            Ok(()) => Ok(self),
            Err(error) => Err(ValueError::new(self, error)),
        }
    }

    /// Checks that the `segment` is valid & is not a dot-segment.
    ///
    /// # Errors
    /// - [Error::InvalidPathSegment] if the `segment` is not valid or is a dot-segment.
    fn check_segment(segment: &str) -> Result<(), Error> {
        if parse::is_valid_chars(segment.as_bytes(), "/?") && DotSegment::parse(segment).is_none() {
            Ok(())
        } else {
            Err(InvalidPathSegment)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Error;
    use crate::Error::InvalidPathSegment;
    use crate::WebUrl;
    use std::str::FromStr;
    use std::string::{String, ToString};

    #[test]
    fn add_segment() {
        let test_cases: &[(&str, &str, Result<&str, Error>)] = &[
            ("http://host/a", "b", Ok("http://host/a/b")),
            ("http://host", "b", Ok("http://host/b")),
            ("http://host/a?q#f", "b", Ok("http://host/a/b?q#f")),
            // A path that ends with a '/' has an empty last segment, which the segment replaces.
            ("http://host/a/", "b", Ok("http://host/a/b")),
            ("http://host/a/", "", Ok("http://host/a/")),
            ("http://host/a", "", Ok("http://host/a/")),
            // The segment is normalized like a segment of a parsed path.
            ("http://host/a", "%7e%41", Ok("http://host/a/~A")),
            (
                "http://host/a",
                "a%2fb%c3%a9",
                Ok("http://host/a/a%2Fb%C3%A9"),
            ),
            ("http://host/a", ".a%2e", Ok("http://host/a/.a.")),
            ("http://host/a", "...", Ok("http://host/a/...")),
            // A segment with a char that is not valid in a segment is an error.
            ("http://host/a", "b/c", Err(InvalidPathSegment)),
            ("http://host/a", "b?c", Err(InvalidPathSegment)),
            ("http://host/a", "b#c", Err(InvalidPathSegment)),
            ("http://host/a", "b c", Err(InvalidPathSegment)),
            ("http://host/a", "%zz", Err(InvalidPathSegment)),
            // A dot-segment is an error in every spelling.
            ("http://host/a", ".", Err(InvalidPathSegment)),
            ("http://host/a", "..", Err(InvalidPathSegment)),
            ("http://host/a", "%2e", Err(InvalidPathSegment)),
            ("http://host/a", ".%2E", Err(InvalidPathSegment)),
        ];
        for (input, segment, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            let result: Result<(), Error> = url.add_segment(segment);
            let result: Result<&str, Error> = result.map(|()| url.as_str());
            assert_eq!(result, *expected, "input={} segment={}", input, segment);

            // The builder gives the same URL, or the unchanged URL with the error.
            let url: WebUrl = WebUrl::from_str(input).unwrap();
            let result: Result<String, (String, Error)> = url
                .with_segment(segment)
                .map(String::from)
                .map_err(|error| (error.value().to_string(), error.error()));
            let expected: Result<String, (String, Error)> = expected
                .map(String::from)
                .map_err(|error| (WebUrl::from_str(input).unwrap().to_string(), error));
            assert_eq!(result, expected, "input={} segment={}", input, segment);
        }
    }
}
