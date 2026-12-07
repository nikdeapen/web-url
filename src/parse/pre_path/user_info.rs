use crate::ParseError;
use crate::ParseError::UserInfoNotSupported;
use crate::parse::is_authority_end;
use core::ops::Range;

/// Checks that the `authority` has no user info.
///
/// - The '@' char is invalid in both a domain name & an IPv6 literal.
/// - So an '@' char in the authority always indicates user info.
/// - A parsed URL holds only the host & the port, so the user info is rejected.
/// - It is rejected rather than dropped, since dropping it would silently drop credentials.
/// - The user info can be split off with `WebUrl::parse_with_user_info` instead.
///
/// # RFC 3986
/// The authority is `[ userinfo "@" ] host [ ":" port ]`.
/// <https://www.rfc-editor.org/rfc/rfc3986#section-3.2.1>
pub(crate) fn check_no_user_info(authority: &str) -> Result<(), ParseError> {
    if authority.as_bytes().contains(&b'@') {
        Err(UserInfoNotSupported)
    } else {
        Ok(())
    }
}

/// Gets the range of the user info in the `url`, without its '@' char.
///
/// - The authority is found as the parse finds it: after the first ':' char & its `//`.
/// - The user info runs to the last '@' char of the authority, so an '@' char in it is invalid.
pub(crate) fn user_info_range(url: &[u8]) -> Option<Range<usize>> {
    let colon: usize = url.iter().position(|c| *c == b':')?;
    if !url[colon..].starts_with(b"://") {
        return None;
    }

    let start: usize = colon + "://".len();
    let authority_len: usize = url[start..]
        .iter()
        .position(|c| is_authority_end(*c))
        .unwrap_or(url.len() - start);
    let at: usize = url[start..start + authority_len]
        .iter()
        .rposition(|c| *c == b'@')?;
    Some(start..start + at)
}

#[cfg(test)]
mod tests {
    use crate::ParseError;
    use crate::ParseError::UserInfoNotSupported;
    use crate::parse::{check_no_user_info, user_info_range};
    use core::ops::Range;

    #[test]
    fn no_user_info() {
        let test_cases: &[(&str, Result<(), ParseError>)] = &[
            // No user info.
            ("", Ok(())),
            ("host", Ok(())),
            ("host:80", Ok(())),
            ("[::1]:80", Ok(())),
            // User info in every form.
            ("user@host", Err(UserInfoNotSupported)),
            ("user:pass@host", Err(UserInfoNotSupported)),
            ("user:@host", Err(UserInfoNotSupported)),
            (":pass@host", Err(UserInfoNotSupported)),
            ("@host", Err(UserInfoNotSupported)),
            ("user:pass@host:8080", Err(UserInfoNotSupported)),
            ("a@b@host", Err(UserInfoNotSupported)),
            ("user@[::1]:80", Err(UserInfoNotSupported)),
            // User info is reported even when it or the rest of the authority is not valid.
            ("us er@host", Err(UserInfoNotSupported)),
            ("user%zz@host", Err(UserInfoNotSupported)),
            ("user@ho st", Err(UserInfoNotSupported)),
            ("user@host:bad", Err(UserInfoNotSupported)),
            ("user@", Err(UserInfoNotSupported)),
        ];
        for (authority, expected) in test_cases {
            let result: Result<(), ParseError> = check_no_user_info(authority);
            assert_eq!(result, *expected, "authority={}", authority);
        }
    }

    #[test]
    fn range() {
        let test_cases: &[(&str, Option<Range<usize>>)] = &[
            ("http://host/", None),
            ("http://user@host/", Some(7..11)),
            ("http://user:pass@host:80/", Some(7..16)),
            ("http://@host/", Some(7..7)),
            ("http://a@b@host/", Some(7..10)),
            ("HTTP://User@[::1]/", Some(7..11)),
            // An '@' char after the authority is not user info.
            ("http://host/@x", None),
            ("http://host?a@b", None),
            ("http://host#a@b", None),
            ("http://u@host/@x", Some(7..8)),
            // A URL without a `://` after its first ':' char has no authority.
            ("http:/user@host/", None),
            ("user@host", None),
            ("a:b://user@host/", None),
        ];
        for (url, expected) in test_cases {
            let result: Option<Range<usize>> = user_info_range(url.as_bytes());
            assert_eq!(result, *expected, "url={}", url);
        }
    }
}
