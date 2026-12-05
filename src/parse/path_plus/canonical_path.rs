use crate::parse::{DotSegment, Octets, decoded_unreserved_len, write_decoded_unreserved};

/// Gets the length of the canonical form of the `path`.
///
/// - The dot-segments are removed.
/// - The octets of the unreserved chars are decoded.
///
/// - The `path` must be valid, so it starts with a '/'.
/// - The `octets` must count the octets of the unreserved chars of the `path`.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2>
pub(crate) fn canonical_path_len(path: &str, octets: Octets) -> usize {
    debug_assert!(Octets::of(path).unreserved == octets.unreserved);

    // A dot spelled `%2e` is the octet of an unreserved char.
    let has_unreserved: bool = octets.unreserved != 0;
    if !may_have_dot_segment(path, has_unreserved) {
        return path.len() - 2 * octets.unreserved;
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
                } else if has_unreserved {
                    // The segment is sized with its own fn rather than with `Octets::of`.
                    // A call to that here measured slower for the URLs that never get here.
                    len += 1 + decoded_unreserved_len(segment);
                } else {
                    len += 1 + segment.len();
                }
            }
        }
    }

    len + (ends_with_dot_segment(path) as usize)
}

/// Writes the canonical form of the `path` to `url`.
///
/// - The dot-segments are removed.
/// - The octets of the unreserved chars are decoded.
/// - The other octets keep their letter case, which is normalized in place with the URL built.
///
/// The `path` must be valid, so it starts with a '/'.
///
/// # RFC 3986
/// <https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2>
pub(crate) fn write_canonical_path(path: &str, url: &mut String) {
    if !may_have_dot_segment(path, path.contains('%')) {
        write_decoded_unreserved(path, url);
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
                write_decoded_unreserved(segment, url);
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
/// The `%2e` searches are skipped when the `path` has no octet to find, as most do not.
fn may_have_dot_segment(path: &str, has_octet: bool) -> bool {
    path.contains("/.") || (has_octet && (path.contains("/%2e") || path.contains("/%2E")))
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
    use crate::parse::{Octets, canonical_path_len, write_canonical_path};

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
            ("/%2ea", "/.a"),
            ("/a%2e", "/a."),
            ("/..%2e", "/..."),
            ("/%2e%2e%2e/a", "/.../a"),
            ("/a/%2e%2e%2e/..", "/a/"),
            // The octet of an unreserved char is the char itself.
            ("/%7Euser", "/~user"),
            ("/%7euser/%41%62%63", "/~user/Abc"),
            ("/a%2Db%5Fc", "/a-b_c"),
            // Any other octet is kept as it is.
            ("/%20", "/%20"),
            ("/%2f/a", "/%2f/a"),
            ("/caf%c3%A9", "/caf%c3%A9"),
            ("/a/%20/..", "/a/"),
            // An encoded '/' char never becomes a segment separator.
            ("/a%2fb/..", "/"),
            ("/a%2F../b", "/a%2F../b"),
            // An octet is never decoded twice.
            ("/%252e%252e/a", "/%252e%252e/a"),
            ("/%2541", "/%2541"),
            // The octets are made canonical in the segments that are kept.
            ("/%61/./%62/../%63", "/a/c"),
            ("/%7e/%2e%2e/%7e%2f", "/~%2f"),
        ];
        for (path, expected) in test_cases {
            let mut result: String = String::new();
            write_canonical_path(path, &mut result);
            assert_eq!(result, *expected, "path={}", path);

            // The length must match what is written exactly; it sizes the URL allocation.
            let len: usize = canonical_path_len(path, Octets::of(path));
            assert_eq!(len, result.len(), "path={}", path);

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
