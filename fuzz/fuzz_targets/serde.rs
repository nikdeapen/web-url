#![no_main]

use libfuzzer_sys::fuzz_target;
use serde::de::Visitor;
use serde::de::value::{
    BorrowedStrDeserializer, BytesDeserializer, Error as DeError, StrDeserializer,
    StringDeserializer,
};
use serde::{Deserialize, Deserializer, Serialize, forward_to_deserialize_any};
use serde_json::Value;
use std::fmt::Debug;
use std::str::FromStr;
use web_url::{Error, Fragment, Path, Query, QueryParam, Scheme, WebUrl};

fuzz_target!(|data: &[u8]| {
    // Every form of the data is read by the rules of `parse`, with the same error.
    let expected: Result<WebUrl, String> = WebUrl::parse(data).map_err(|error| error.to_string());

    assert_eq!(read(BytesDeserializer::new(data)), expected);
    assert_eq!(read(ByteBufDeserializer::new(data.to_vec())), expected);
    if let Ok(text) = std::str::from_utf8(data) {
        assert_eq!(read(BorrowedStrDeserializer::new(text)), expected);
        assert_eq!(read(StrDeserializer::new(text)), expected);
        assert_eq!(read(StringDeserializer::new(String::from(text))), expected);
        check_json(text, &expected);
        check_parts(text);
    }
    check_postcard(data);

    if let Ok(url) = expected {
        check_round_trip(&url);
    }
});

/// Reads a [WebUrl] from the `deserializer`, with the message of its error.
fn read<'de, D>(deserializer: D) -> Result<WebUrl, String>
where
    D: Deserializer<'de, Error = DeError>,
{
    WebUrl::deserialize(deserializer).map_err(|error| error.to_string())
}

/// Checks that the `text` is read from JSON by the rules of `parse`.
///
/// - A JSON string escapes its quotes & control chars, so those are read from a buffer.
/// - A JSON value holds an owned string, which is read with `TryFrom<String>`.
fn check_json(text: &str, expected: &Result<WebUrl, String>) {
    let json: String = serde_json::to_string(text).unwrap();
    let result: Option<WebUrl> = serde_json::from_str(&json).ok();
    assert_eq!(result.as_ref(), expected.as_ref().ok());

    let value: Value = Value::String(String::from(text));
    let result: Result<WebUrl, String> =
        serde_json::from_value(value).map_err(|error| error.to_string());
    assert_eq!(result, *expected);
}

/// Checks that each part type is read from the borrowed `text` by the rules of its `new`.
fn check_parts(text: &str) {
    check_part(text, Scheme::new(text));
    check_part(text, Path::new(text));
    check_part(text, Query::new(text));
    check_part(text, QueryParam::new(text));
    check_part(text, Fragment::new(text));
}

/// Checks that a part is read from the borrowed `text` as the `expected` & written as the `text`.
fn check_part<'a, T>(text: &'a str, expected: Result<T, Error>)
where
    T: Deserialize<'a> + Serialize + PartialEq + Debug,
{
    let deserializer: BorrowedStrDeserializer<DeError> = BorrowedStrDeserializer::new(text);
    let result: Result<T, String> = T::deserialize(deserializer).map_err(|error| error.to_string());
    let expected: Result<T, String> = expected.map_err(|error| error.to_string());
    assert_eq!(result, expected);

    if let Ok(part) = expected {
        let json: String = serde_json::to_string(&part).unwrap();
        assert_eq!(json, serde_json::to_string(text).unwrap());
    }
}

/// Checks that the `data` is read as a postcard string by the rules of `parse`.
fn check_postcard(data: &[u8]) {
    let text: Option<&str> = postcard::from_bytes(data).ok();
    let expected: Option<WebUrl> = text.and_then(|text| WebUrl::from_str(text).ok());
    assert_eq!(postcard::from_bytes(data).ok(), expected);
}

/// Checks that the `url` is written as its string & read back from the JSON & postcard forms.
fn check_round_trip(url: &WebUrl) {
    let json: String = serde_json::to_string(url).unwrap();
    assert_eq!(json, serde_json::to_string(url.as_str()).unwrap());
    let result: WebUrl = serde_json::from_str(&json).unwrap();
    assert_eq!(result, *url);

    let bytes: Vec<u8> = postcard::to_allocvec(url).unwrap();
    assert_eq!(bytes, postcard::to_allocvec(url.as_str()).unwrap());
    let result: WebUrl = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(result, *url);
}

/// A deserializer that gives its bytes to the visitor as an owned buffer.
///
/// The `serde` crate has no such deserializer & a format only does this for input it owns.
struct ByteBufDeserializer {
    bytes: Vec<u8>,
}

impl ByteBufDeserializer {
    //! Construction

    /// Creates a new [ByteBufDeserializer] that gives the `bytes` to the visitor.
    fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }
}

impl<'de> Deserializer<'de> for ByteBufDeserializer {
    type Error = DeError;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: Visitor<'de>,
    {
        visitor.visit_byte_buf(self.bytes)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier
        ignored_any
    }
}
