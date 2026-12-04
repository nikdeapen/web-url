/// A dot-segment of a path.
///
/// A dot is the '.' char or its `%2e` spelling, in either letter case.
///
/// # RFC 3986
/// A percent-encoded unreserved char is equivalent to the char itself, so `%2e` is a '.' char.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-2.3>
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum DotSegment {
    /// A segment of one dot, which is removed.
    Single,

    /// A segment of two dots, which is removed along with the segment before it.
    Double,
}

impl DotSegment {
    //! Construction

    /// Parses the dot-segment from the `segment`, which is `None` for an ordinary segment.
    pub(crate) fn parse(segment: &str) -> Option<Self> {
        let rest: &[u8] = Self::strip_dot(segment.as_bytes())?;
        if rest.is_empty() {
            Some(Self::Single)
        } else if Self::strip_dot(rest)?.is_empty() {
            Some(Self::Double)
        } else {
            None
        }
    }

    /// Strips the dot from the start of the `segment`, which is `None` when it has no dot there.
    fn strip_dot(segment: &[u8]) -> Option<&[u8]> {
        match segment {
            [b'.', rest @ ..] | [b'%', b'2', b'e' | b'E', rest @ ..] => Some(rest),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parse::DotSegment;

    #[test]
    fn parse() {
        let test_cases: &[(&str, Option<DotSegment>)] = &[
            (".", Some(DotSegment::Single)),
            ("%2e", Some(DotSegment::Single)),
            ("%2E", Some(DotSegment::Single)),
            ("..", Some(DotSegment::Double)),
            (".%2e", Some(DotSegment::Double)),
            ("%2E.", Some(DotSegment::Double)),
            ("%2e%2E", Some(DotSegment::Double)),
            // Only a whole segment of one or two dots is a dot-segment.
            ("", None),
            ("a", None),
            (".a", None),
            ("a.", None),
            ("...", None),
            ("%2ea", None),
            ("..%2e", None),
            ("%2e%2e%2e", None),
            // Only the '.' char has a dot spelling.
            ("%2", None),
            ("%2f", None),
            ("%252e", None),
        ];
        for (segment, expected) in test_cases {
            let result: Option<DotSegment> = DotSegment::parse(segment);
            assert_eq!(result, *expected, "segment={}", segment);
        }
    }
}
