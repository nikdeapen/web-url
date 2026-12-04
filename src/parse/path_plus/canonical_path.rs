use crate::parse::DotSegment;

/// Gets the length of the `path` with the dot-segments removed.
///
/// The `path` must be valid, so it starts with a '/'.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-5.2.4>
pub(crate) fn canonical_path_len(path: &str) -> usize {
    if !may_have_dot_segment(path) {
        return path.len();
    }

    // The segments are scanned in reverse so the segments a ".." removes are known without a stack:
    // a ".." raises the skip count & the next kept segment lowers it.
    let mut len: usize = 0;
    let mut skip: usize = 0;
    for segment in path[1..].rsplit('/') {
        match DotSegment::parse(segment) {
            Some(DotSegment::Single) => {}
            Some(DotSegment::Double) => skip += 1,
            None => {
                if skip != 0 {
                    skip -= 1;
                } else {
                    len += 1 + segment.len();
                }
            }
        }
    }

    len + (ends_with_dot_segment(path) as usize)
}

/// Writes the `path` to `url` with the dot-segments removed.
///
/// The `path` must be valid, so it starts with a '/'.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-5.2.4>
pub(crate) fn write_canonical_path(path: &str, url: &mut String) {
    if !may_have_dot_segment(path) {
        url.push_str(path);
        return;
    }

    // The segments are written as they are scanned & a ".." truncates the last written segment, so
    // the written path is the segment stack. The truncation never reaches past `start`, which is
    // what keeps a leading ".." from escaping the path.
    let start: usize = url.len();
    for segment in path[1..].split('/') {
        match DotSegment::parse(segment) {
            Some(DotSegment::Single) => {}
            Some(DotSegment::Double) => {
                if let Some(index) = url[start..].rfind('/') {
                    url.truncate(start + index);
                }
            }
            None => {
                url.push('/');
                url.push_str(segment);
            }
        }
    }

    if ends_with_dot_segment(path) {
        url.push('/');
    }
}

/// Checks if the `path` may have a dot-segment.
///
/// A dot-segment always follows a '/' & starts with a dot.
/// The '%' char is searched for first since most paths have none, which skips the `%2e` searches.
fn may_have_dot_segment(path: &str) -> bool {
    path.contains("/.") || (path.contains('%') && (path.contains("/%2e") || path.contains("/%2E")))
}

/// Checks if the last segment of the `path` is a dot-segment.
///
/// Removing it leaves the canonical path ending with a '/'.
fn ends_with_dot_segment(path: &str) -> bool {
    path.rsplit_once('/')
        .is_some_and(|(_, last)| DotSegment::parse(last).is_some())
}

#[cfg(test)]
mod tests {
    use crate::parse::{canonical_path_len, write_canonical_path};

    #[test]
    fn canonical_path() {
        let test_cases: &[(&str, &str)] = &[
            // A path with no dot-segments is unchanged.
            ("/", "/"),
            ("//", "//"),
            ("/a", "/a"),
            ("/a/", "/a/"),
            ("/a/b", "/a/b"),
            // A "." segment is dropped.
            ("/.", "/"),
            ("/./", "/"),
            ("/a/.", "/a/"),
            ("/a/./b", "/a/b"),
            // A ".." segment drops itself & the segment before it.
            ("/..", "/"),
            ("/../", "/"),
            ("/a/..", "/"),
            ("/a/../", "/"),
            ("/a/b/..", "/a/"),
            ("/a/b/../c", "/a/c"),
            ("/a/b/../../c", "/c"),
            ("/a//../b", "/a/b"),
            // A ".." segment at the root has nothing to drop.
            ("/../a", "/a"),
            ("/../../a", "/a"),
            ("/a/../..", "/"),
            // Only a whole segment is a dot-segment.
            ("/..a", "/..a"),
            ("/a..", "/a.."),
            ("/.a/..", "/"),
            // A dot may be spelled `%2e`, in either letter case.
            ("/%2e", "/"),
            ("/%2E/", "/"),
            ("/a/%2e/b", "/a/b"),
            ("/%2e%2e", "/"),
            ("/a/%2e%2e", "/"),
            ("/a/b/%2e%2e", "/a/"),
            ("/a/b/%2E%2e/c", "/a/c"),
            ("/a/b/.%2e/c", "/a/c"),
            ("/a/b/%2E./c", "/a/c"),
            ("/%2e%2e/%2e%2e/a", "/a"),
            // Only a whole segment is a dot-segment, however its dots are spelled.
            ("/%2ea", "/%2ea"),
            ("/a%2e", "/a%2e"),
            ("/..%2e", "/..%2e"),
            ("/%2e%2e%2e/a", "/%2e%2e%2e/a"),
            // Any other escape is ordinary text.
            ("/%2f/a", "/%2f/a"),
            ("/a/%20/..", "/a/"),
            ("/%252e%252e/a", "/%252e%252e/a"),
        ];
        for (path, expected) in test_cases {
            let mut result: String = String::new();
            write_canonical_path(path, &mut result);
            assert_eq!(result, *expected, "path={}", path);

            // The length must match what is written exactly; it sizes the URL allocation.
            assert_eq!(canonical_path_len(path), result.len(), "path={}", path);

            // The canonical path is the canonical form, so canonicalizing it again must not change
            // it.
            let mut again: String = String::new();
            write_canonical_path(result.as_str(), &mut again);
            assert_eq!(again, result, "path={}", path);
        }
    }

    #[test]
    fn canonical_path_appends() {
        let mut result: String = String::from("https://host");
        write_canonical_path("/a/../../b", &mut result);
        assert_eq!(result, "https://host/b");
    }
}
