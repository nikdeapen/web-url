use crate::serde::BorrowedStrVisitor;
use crate::{Fragment, Path, Query, QueryParam, Scheme};

/// Implements [serde::Serialize] for a part type, which is written as its string.
macro_rules! impl_serialize_str {
    ($ty:ident) => {
        /// The part is written as its string in every format.
        impl ::serde::Serialize for $ty<'_> {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: ::serde::Serializer,
            {
                serializer.serialize_str(self.as_str())
            }
        }
    };
}

/// Implements [serde::Deserialize] for a part type, which borrows its string from the input.
macro_rules! impl_deserialize_borrowed {
    ($ty:ident, $expecting:literal) => {
        /// The part is read from a string with the same rules as `new`, so it is not normalized.
        ///
        /// - The part borrows from the input, so it is read from a borrowed string.
        /// - A borrowed byte string that is UTF-8 is read as a string.
        /// - A string with escapes or an owned string is not read.
        /// - No error shows the text, since a part of a URL can hold a secret like a token.
        impl<'de: 'a, 'a> ::serde::Deserialize<'de> for $ty<'a> {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: ::serde::Deserializer<'de>,
            {
                deserializer.deserialize_str(BorrowedStrVisitor::new($expecting))
            }
        }
    };
}

impl_serialize_str!(Scheme);
impl_serialize_str!(Path);
impl_serialize_str!(Query);
impl_serialize_str!(Fragment);

/// The param is written as its string in every format.
///
/// The name & value are separate strings, so the param is written with its `Display` output.
impl ::serde::Serialize for QueryParam<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ::serde::Serializer,
    {
        serializer.collect_str(self)
    }
}

impl_deserialize_borrowed!(Scheme, "a borrowed URL scheme string");
impl_deserialize_borrowed!(Path, "a borrowed URL path string");
impl_deserialize_borrowed!(Query, "a borrowed URL query string");
impl_deserialize_borrowed!(QueryParam, "a borrowed URL query param string");
impl_deserialize_borrowed!(Fragment, "a borrowed URL fragment string");

#[cfg(test)]
mod tests {
    use crate::{Fragment, Path, Query, QueryParam, Scheme};
    use serde::de::IntoDeserializer;
    use serde::de::value::{
        BorrowedBytesDeserializer, BorrowedStrDeserializer, BytesDeserializer, Error as DeError,
    };
    use serde::{Deserialize, Serialize};
    use std::string::{String, ToString};
    use std::vec::Vec;

    /// Reads a part from the `json` & writes it back, with the message of any error.
    type Read = fn(&str) -> Result<String, String>;

    /// Reads a part of type `T` from the `json` & writes it back.
    fn round_trip<'a, T>(json: &'a str) -> Result<String, String>
    where
        T: Deserialize<'a> + Serialize,
    {
        let part: T = serde_json::from_str(json).map_err(|error| error.to_string())?;
        serde_json::to_string(&part).map_err(|error| error.to_string())
    }

    #[test]
    fn json() {
        let scheme: Read = |json| round_trip::<Scheme>(json);
        let path: Read = |json| round_trip::<Path>(json);
        let query: Read = |json| round_trip::<Query>(json);
        let param: Read = |json| round_trip::<QueryParam>(json);
        let fragment: Read = |json| round_trip::<Fragment>(json);
        let test_cases: &[(Read, &str, Result<&str, &str>)] = &[
            // A part reads back as the same string, without being normalized.
            (scheme, "\"https\"", Ok("\"https\"")),
            (path, "\"/a/../%7e\"", Ok("\"/a/../%7e\"")),
            (query, "\"?a=1&b\"", Ok("\"?a=1&b\"")),
            (param, "\"a=1\"", Ok("\"a=1\"")),
            (param, "\"a\"", Ok("\"a\"")),
            (fragment, "\"#f\"", Ok("\"#f\"")),
            // The error is the one of `new`.
            (scheme, "\"HTTPS\"", Err("invalid scheme")),
            (path, "\"a\"", Err("invalid path")),
            (query, "\"a\"", Err("invalid query")),
            (param, "\"a&b\"", Err("invalid query param")),
            (fragment, "\"f\"", Err("invalid fragment")),
            // A string with an escape is not borrowed from the input, so it is not read.
            (
                path,
                "\"/\\u0061\"",
                Err("expected a borrowed URL path string"),
            ),
            (path, "42", Err("expected a borrowed URL path string")),
        ];
        for (read, json, expected) in test_cases {
            match (read(json), expected) {
                (Ok(result), Ok(expected)) => assert_eq!(result, *expected, "json={}", json),
                (Err(error), Err(expected)) => {
                    assert!(error.contains(expected), "json={} error={}", json, error)
                }
                (result, _) => panic!("json={} result={:?}", json, result),
            }
        }
    }

    /// Reads a path from a fixed input with one of the deserializers.
    type ReadPath = fn() -> Result<Path<'static>, DeError>;

    #[test]
    fn deserializers() {
        let test_cases: &[(&str, ReadPath, Result<&str, &str>)] = &[
            (
                "borrowed str",
                || Path::deserialize(BorrowedStrDeserializer::new("/a")),
                Ok("/a"),
            ),
            (
                "borrowed bytes",
                || Path::deserialize(BorrowedBytesDeserializer::new(b"/a")),
                Ok("/a"),
            ),
            (
                "str",
                || Path::deserialize("/a".into_deserializer()),
                Err("invalid type: a string that is not borrowed"),
            ),
            (
                "bytes",
                || Path::deserialize(BytesDeserializer::new(b"/a")),
                Err("invalid type: a byte string that is not borrowed"),
            ),
        ];
        for (deserializer, read, expected) in test_cases {
            let result: Result<&str, String> =
                read().map(Path::as_str).map_err(|error| error.to_string());
            match (result, expected) {
                (Ok(path), Ok(expected)) => assert_eq!(path, *expected, "{}", deserializer),
                (Err(error), Err(expected)) => {
                    assert!(
                        error.starts_with(expected),
                        "{} error={}",
                        deserializer,
                        error
                    )
                }
                (result, _) => panic!("{} result={:?}", deserializer, result),
            }
        }
    }

    #[test]
    fn error_hides_text() {
        let text: &str = "?token=secret\u{e9}";
        let errors: [DeError; 7] = [
            Query::deserialize(BorrowedStrDeserializer::new(text)).unwrap_err(),
            Query::deserialize(text.into_deserializer()).unwrap_err(),
            Query::deserialize(BorrowedBytesDeserializer::new(b"?token=secret\xff")).unwrap_err(),
            Query::deserialize(BytesDeserializer::new(text.as_bytes())).unwrap_err(),
            Path::deserialize(BorrowedStrDeserializer::new("/secret x")).unwrap_err(),
            Fragment::deserialize(BorrowedStrDeserializer::new("#secret x")).unwrap_err(),
            QueryParam::deserialize(BorrowedStrDeserializer::new("token=secret&")).unwrap_err(),
        ];
        for error in errors {
            let error: String = error.to_string();
            assert!(!error.contains("secret"), "error={}", error);
        }
    }

    #[test]
    fn postcard() {
        let path: Path = Path::new("/a/b").unwrap();
        let bytes: Vec<u8> = postcard::to_allocvec(&path).unwrap();
        let expected: Vec<u8> = postcard::to_allocvec("/a/b").unwrap();
        assert_eq!(bytes, expected, "a part is written as its string");

        let parsed: Path = postcard::from_bytes(bytes.as_slice()).unwrap();
        assert_eq!(parsed, path);
    }
}
