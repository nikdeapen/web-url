use crate::{ParseError, Path, PathSegments, percent_decode};
use alloc::borrow::Cow;
use core::iter::FusedIterator;

impl<'a> Path<'a> {
    //! Decoded Segments

    /// Gets the decoded segments.
    pub const fn decoded_segments(self) -> DecodedPathSegments<'a> {
        DecodedPathSegments {
            segments: self.segments(),
        }
    }
}

/// An iterator over the decoded segments of a path.
///
/// - A segment is borrowed when it has no percent-encoded octet.
/// - A segment that does not decode to valid UTF-8 is a [ParseError::InvalidUtf8] error.
/// - An encoded '/' char stays in its segment, so a decoded segment may have a '/' char.
/// - A '+' char is not a space, since a path is not form-encoded.
/// - A path made with `new` may have dot-segments, so a decoded segment may be `.` or `..`.
#[must_use]
#[derive(Clone, Debug)]
pub struct DecodedPathSegments<'a> {
    segments: PathSegments<'a>,
}

impl<'a> Iterator for DecodedPathSegments<'a> {
    type Item = Result<Cow<'a, str>, ParseError>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.segments.next().map(percent_decode)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.segments.size_hint()
    }
}

impl<'a> DoubleEndedIterator for DecodedPathSegments<'a> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.segments.next_back().map(percent_decode)
    }
}

impl<'a> FusedIterator for DecodedPathSegments<'a> {}

#[cfg(test)]
mod tests {
    use crate::ParseError::InvalidUtf8;
    use crate::{ParseError, Path};
    use std::borrow::Cow;

    type Segment<'a> = Result<&'a str, ParseError>;

    #[test]
    fn decoded_segments() {
        let test_cases: &[(&str, &[Segment])] = &[
            ("/", &[Ok("")]),
            ("/a", &[Ok("a")]),
            ("/the/path/", &[Ok("the"), Ok("path"), Ok("")]),
            ("/my%20files/caf%C3%A9", &[Ok("my files"), Ok("caf\u{e9}")]),
            // An encoded '/' char is part of its segment, not a separator.
            ("/a%2Fb/c", &[Ok("a/b"), Ok("c")]),
            // A '+' char is not a space in a path.
            ("/a+b", &[Ok("a+b")]),
            // A segment that is not valid UTF-8 is an error & the rest are unaffected.
            ("/a/%FF/b", &[Ok("a"), Err(InvalidUtf8), Ok("b")]),
        ];
        for (path, expected) in test_cases {
            let path: Path = Path::new(path).unwrap();
            let decoded: Vec<Result<Cow<str>, ParseError>> = path.decoded_segments().collect();
            let result: Vec<Segment> = decoded
                .iter()
                .map(|s| s.as_deref().map_err(|e| *e))
                .collect();
            assert_eq!(result.as_slice(), *expected, "path={}", path);

            let mut reversed: Vec<Result<Cow<str>, ParseError>> =
                path.decoded_segments().rev().collect();
            reversed.reverse();
            assert_eq!(reversed, decoded, "path={}", path);
        }
    }
}
