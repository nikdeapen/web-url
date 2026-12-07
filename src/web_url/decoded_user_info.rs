use crate::{UserInfo, WebUrl, percent_encoded_len, push_percent_encoded};
use alloc::string::String;

impl WebUrl {
    //! Decoded User Info
    //!
    //! - A [WebUrl] never holds user info, so the URL with it is written as a string.
    //! - Every char but the RFC 3986 unreserved chars is encoded, so a ':' or '@' char is safe.

    /// Writes this URL with the user info of the decoded `username` & `password` after its `//`.
    ///
    /// - The string reads back with [WebUrl::parse_with_user_info] to this URL.
    /// - Its user info decodes to the `username` & `password`.
    ///
    /// # Panics
    /// Panics if the encoded user info is too long to allocate.
    #[must_use]
    pub fn to_string_with_decoded_user_info(
        &self,
        username: &str,
        password: Option<&str>,
    ) -> String {
        let password_len: usize = password.map_or(0, |password| {
            percent_encoded_len(password).saturating_add(1)
        });
        let len: usize = percent_encoded_len(username).saturating_add(password_len);

        // A length that cannot be allocated panics here, before any text is encoded.
        let mut user_info: String = String::with_capacity(len);
        push_percent_encoded(&mut user_info, username);
        if let Some(password) = password {
            user_info.push(':');
            push_percent_encoded(&mut user_info, password);
        }

        // Only the unreserved chars are left as they are, so the encoded user info is valid.
        let user_info: UserInfo = unsafe { UserInfo::new_unchecked(user_info.as_str()) };
        user_info.to_url_string(self)
    }
}

#[cfg(test)]
mod tests {
    use crate::{UserInfo, WebUrl};
    use std::format;
    use std::str::FromStr;
    use std::string::String;

    #[test]
    fn to_string_with_decoded_user_info() {
        let test_cases: &[(&str, &str, Option<&str>, &str)] = &[
            (
                "http://host/",
                "user",
                Some("pass"),
                "http://user:pass@host/",
            ),
            (
                "http://host:80/p?q#f",
                "user",
                None,
                "http://user@host:80/p?q#f",
            ),
            ("http://[::1]/", "", Some(""), "http://:@[::1]/"),
            // A ':' or '@' char is encoded, so it stays in its part.
            (
                "s://host/",
                "a:b@c",
                Some("p@ss:w/rd"),
                "s://a%3Ab%40c:p%40ss%3Aw%2Frd@host/",
            ),
            // A space is `%20` & a '+' or '%' char is encoded too.
            (
                "http://host/",
                "caf\u{e9} +",
                Some("%"),
                "http://caf%C3%A9%20%2B:%25@host/",
            ),
        ];
        for (url, username, password, expected) in test_cases {
            let message: String =
                format!("url={} username={} password={:?}", url, username, password);
            let url: WebUrl = WebUrl::from_str(url).unwrap();
            let result: String = url.to_string_with_decoded_user_info(username, *password);
            assert_eq!(result, *expected, "{}", message);

            // The string reads back as the same URL, with user info that decodes to the text.
            let (parsed, user_info): (WebUrl, Option<UserInfo>) =
                WebUrl::parse_with_user_info(result.as_bytes()).unwrap();
            let user_info: UserInfo = user_info.unwrap();
            assert_eq!(parsed, url, "{}", message);
            assert_eq!(
                user_info.decoded_username().unwrap(),
                *username,
                "{}",
                message
            );
            let decoded: Option<String> = user_info.decoded_password().unwrap().map(String::from);
            assert_eq!(decoded.as_deref(), *password, "{}", message);
        }
    }
}
