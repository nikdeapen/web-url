use crate::WebUrl;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Formatter;
use core::str::FromStr;
use serde::de::{Error, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A [WebUrl] is written as its string in every format.
impl Serialize for WebUrl {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

/// A [WebUrl] is read from a string with the same rules as `from_str`, so it is normalized.
///
/// - An owned string is parsed with `TryFrom<String>`, which reuses its buffer.
/// - A byte string is checked as ASCII rather than as UTF-8, like `WebUrl::parse` does.
/// - An owned ASCII byte string is parsed with `TryFrom<String>` too, so it reuses its buffer.
impl<'de> Deserialize<'de> for WebUrl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_string(WebUrlVisitor)
    }
}

/// A serde visitor that parses a [WebUrl] from a string or a byte string.
#[must_use]
struct WebUrlVisitor;

impl Visitor<'_> for WebUrlVisitor {
    type Value = WebUrl;

    fn expecting(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.write_str("a web-based URL string")
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        WebUrl::from_str(v).map_err(E::custom)
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: Error,
    {
        WebUrl::try_from(v).map_err(E::custom)
    }

    fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
    where
        E: Error,
    {
        WebUrl::parse(v).map_err(E::custom)
    }

    fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
    where
        E: Error,
    {
        if v.is_ascii() {
            self.visit_string(unsafe { String::from_utf8_unchecked(v) })
        } else {
            // A byte that is not ASCII is invalid in every part, so this always fails.
            self.visit_bytes(&v)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::serde::web_url::WebUrlVisitor;
    use crate::{Error, WebUrl};
    use serde::Deserializer;
    use serde::de::Visitor;
    use serde::de::value::{BytesDeserializer, Error as DeError};
    use serde_json::Value;
    use std::format;
    use std::str::FromStr;
    use std::string::{String, ToString};
    use std::vec::Vec;

    #[test]
    fn json() {
        let test_cases: &[(&str, Result<&str, &str>)] = &[
            // A normalized URL reads back unchanged.
            ("\"http://host/p?q#f\"", Ok("http://host/p?q#f")),
            // The URL is normalized like a parsed URL.
            ("\"HTTP://HOST:0080/%7e/../a\"", Ok("http://host:80/a")),
            ("\"http://host\"", Ok("http://host/")),
            // An escaped string is unescaped before it is parsed.
            ("\"http://host/\\u0070\"", Ok("http://host/p")),
            ("\"HTTP://HOST/\\u0070\"", Ok("http://host/p")),
            // The error is the one of the parse, or of the type for a value that is not a string.
            ("\"http://ho st/\"", Err("invalid host")),
            ("\"http://host/caf\\u00e9\"", Err("invalid path")),
            ("42", Err("expected a web-based URL string")),
        ];
        for (json, expected) in test_cases {
            let result: Result<String, String> = serde_json::from_str::<WebUrl>(json)
                .map(|url| url.to_string())
                .map_err(|error| error.to_string());
            match (result, expected) {
                (Ok(url), Ok(expected)) => assert_eq!(url, *expected, "json={}", json),
                (Err(error), Err(expected)) => {
                    assert!(error.contains(expected), "json={} error={}", json, error)
                }
                (result, _) => panic!("json={} result={:?}", json, result),
            }

            if let Ok(expected) = expected {
                let url: WebUrl = WebUrl::from_str(expected).unwrap();
                let json: String = serde_json::to_string(&url).unwrap();
                assert_eq!(json, format!("\"{}\"", expected), "url={}", url);
            }
        }
    }

    #[test]
    fn owned_string() {
        // An owned string is parsed with `TryFrom<String>`, so a normalized URL keeps its buffer.
        let text: String = String::from("http://host/p");
        let buffer: *const u8 = text.as_ptr();
        let url: WebUrl = serde_json::from_value(Value::String(text)).unwrap();
        assert_eq!(url.as_str(), "http://host/p");
        assert_eq!(url.as_str().as_ptr(), buffer);

        let url: WebUrl = serde_json::from_value(Value::from("HTTP://HOST")).unwrap();
        assert_eq!(url.as_str(), "http://host/");
    }

    #[test]
    fn error_hides_text() {
        // The error of an owned string holds the string, but no message ever shows it.
        let test_cases: &[(&str, &str)] = &[
            ("http://user:secret@host/", "user info"),
            ("http://host/p?token=secret x", "invalid query"),
            ("http://host/secret x", "invalid path"),
        ];
        for (url, expected) in test_cases {
            let value: Value = Value::from(*url);
            let error: String = serde_json::from_value::<WebUrl>(value)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains(expected),
                "owned url={} error={}",
                url,
                error
            );
            assert!(
                !error.contains("secret"),
                "owned url={} error={}",
                url,
                error
            );

            let json: String = serde_json::to_string(url).unwrap();
            let error: String = serde_json::from_str::<WebUrl>(json.as_str())
                .unwrap_err()
                .to_string();
            assert!(
                !error.contains("secret"),
                "borrowed url={} error={}",
                url,
                error
            );
        }
    }

    #[test]
    fn postcard() {
        let url: WebUrl = WebUrl::from_str("http://host/p?q#f").unwrap();
        let bytes: Vec<u8> = postcard::to_allocvec(&url).unwrap();
        let expected: Vec<u8> = postcard::to_allocvec("http://host/p?q#f").unwrap();
        assert_eq!(bytes, expected, "a URL is written as its string");

        let parsed: WebUrl = postcard::from_bytes(bytes.as_slice()).unwrap();
        assert_eq!(parsed, url);
    }

    #[test]
    fn bytes() {
        let test_cases: &[(&[u8], Result<&str, Error>)] = &[
            (b"http://host/p", Ok("http://host/p")),
            (b"HTTP://HOST", Ok("http://host/")),
            (b"http://ho st/", Err(Error::InvalidHost)),
            (b"http://host/caf\xc3\xa9", Err(Error::InvalidPath)),
            (b"http://host/\xff", Err(Error::InvalidPath)),
        ];
        for (input, expected) in test_cases {
            let expected: Result<String, String> = expected
                .map(String::from)
                .map_err(|error| error.to_string());

            let deserializer: BytesDeserializer<DeError> = BytesDeserializer::new(input);
            let result: Result<String, String> = deserializer
                .deserialize_string(WebUrlVisitor)
                .map(|url| url.to_string())
                .map_err(|error| error.to_string());
            assert_eq!(result, expected, "bytes input={}", input.escape_ascii());

            let result: Result<String, String> = WebUrlVisitor
                .visit_byte_buf::<DeError>(input.to_vec())
                .map(|url| url.to_string())
                .map_err(|error| error.to_string());
            assert_eq!(result, expected, "byte_buf input={}", input.escape_ascii());
        }
    }
}
