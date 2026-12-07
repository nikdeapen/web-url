/// Splits the `s` at its first `c` char, which is in neither part.
///
/// - The second part is `None` when the `s` has no `c` char.
/// - The char is found by hand since `str::split_once` is not const.
#[inline]
pub(crate) const fn split_at_first(s: &str, c: u8) -> (&str, Option<&str>) {
    let bytes: &[u8] = s.as_bytes();
    let mut index: usize = 0;
    while index < bytes.len() {
        if bytes[index] == c {
            let (before, after) = s.split_at(index);
            let (_, after) = after.split_at(1);
            return (before, Some(after));
        }
        index += 1;
    }
    (s, None)
}

#[cfg(test)]
mod tests {
    use crate::parse::split_at_first;

    #[test]
    fn split() {
        let test_cases: &[(&str, (&str, Option<&str>))] = &[
            ("", ("", None)),
            ("a", ("a", None)),
            ("=", ("", Some(""))),
            ("a=", ("a", Some(""))),
            ("=b", ("", Some("b"))),
            ("a=b=c", ("a", Some("b=c"))),
            ("\u{e9}=\u{e9}", ("\u{e9}", Some("\u{e9}"))),
        ];
        for (s, expected) in test_cases {
            let result: (&str, Option<&str>) = split_at_first(s, b'=');
            assert_eq!(result, *expected, "s={}", s);
        }
    }
}
