use crate::Error::InvalidQueryParam;
use crate::{Error, form_decode, parse};
use alloc::borrow::Cow;
use core::fmt::{Alignment, Debug, Display, Formatter, Write};
use core::iter::once;

/// A web-based URL query parameter.
///
/// - The `name` may be empty.
/// - The `value` may be empty or absent.
/// - The `name` never has a '=' or '&' char & the `value` never has a '&' char.
/// - Those chars are written as their octets instead, like `%3D` & `%26`.
///
/// # Examples
/// ```
/// use web_url::QueryParam;
///
/// let param: QueryParam = QueryParam::new("q=a+%26+b").unwrap();
/// assert_eq!(param.name(), "q");
/// assert_eq!(param.value(), Some("a+%26+b"));
/// assert_eq!(param.decoded_value().unwrap().as_deref(), Some("a & b"));
/// assert_eq!(QueryParam::new("flag").unwrap().value(), None);
/// ```
///
/// # WHATWG
/// The `name=value` convention comes from `application/x-www-form-urlencoded`, not RFC 3986.
/// <https://url.spec.whatwg.org/#application/x-www-form-urlencoded>
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
pub struct QueryParam<'a> {
    name: &'a str,
    value: Option<&'a str>,
}

impl<'a> QueryParam<'a> {
    //! Validation

    /// Checks if the `name` is valid.
    #[must_use]
    pub const fn is_valid_name(name: &str) -> bool {
        parse::is_valid_chars(name.as_bytes(), "&=")
    }

    /// Checks if the `value` is valid.
    #[must_use]
    pub const fn is_valid_value(value: &str) -> bool {
        parse::is_valid_chars(value.as_bytes(), "&")
    }

    /// Checks if the `param` is valid.
    #[must_use]
    pub const fn is_valid(param: &str) -> bool {
        let (name, value) = Self::split(param);
        Self::is_valid_parts(name, value)
    }

    /// Checks if the `name` & optional `value` are valid.
    const fn is_valid_parts(name: &str, value: Option<&str>) -> bool {
        Self::is_valid_name(name)
            && match value {
                Some(value) => Self::is_valid_value(value),
                None => true,
            }
    }

    /// Splits the `param` into a name & optional value on the first '=' char.
    #[inline]
    const fn split(param: &str) -> (&str, Option<&str>) {
        let bytes: &[u8] = param.as_bytes();
        let mut index: usize = 0;
        while index < bytes.len() {
            if bytes[index] == b'=' {
                let (name, value) = param.split_at(index);
                let (_, value) = value.split_at(1);
                return (name, Some(value));
            }
            index += 1;
        }
        (param, None)
    }
}

impl<'a> QueryParam<'a> {
    //! Construction

    /// Creates a new query parameter.
    ///
    /// # Errors
    /// - [Error::InvalidQueryParam] if the `param` is not valid.
    pub const fn new(param: &'a str) -> Result<Self, Error> {
        let (name, value) = Self::split(param);
        Self::from_parts(name, value)
    }

    /// Creates a new query parameter.
    ///
    /// # Safety
    /// The `param` must be valid.
    #[inline]
    pub const unsafe fn new_unchecked(param: &'a str) -> Self {
        // A valid param split at its first '=' char is a valid name & value.
        let (name, value) = Self::split(param);
        unsafe { Self::from_parts_unchecked(name, value) }
    }

    /// Creates a new query parameter from the `name` & optional `value`.
    ///
    /// # Errors
    /// - [Error::InvalidQueryParam] if the `name` or `value` is not valid.
    pub const fn from_parts(name: &'a str, value: Option<&'a str>) -> Result<Self, Error> {
        if Self::is_valid_parts(name, value) {
            Ok(Self { name, value })
        } else {
            Err(InvalidQueryParam)
        }
    }

    /// Creates a new query parameter from the `name` & optional `value`.
    ///
    /// # Safety
    /// The `name` & `value` must be valid.
    pub const unsafe fn from_parts_unchecked(name: &'a str, value: Option<&'a str>) -> Self {
        debug_assert!(Self::is_valid_parts(name, value));

        Self { name, value }
    }
}

impl<'a> TryFrom<&'a str> for QueryParam<'a> {
    type Error = Error;

    fn try_from(param: &'a str) -> Result<Self, Self::Error> {
        Self::new(param)
    }
}

impl<'a> QueryParam<'a> {
    //! Properties

    /// Gets the name.
    #[must_use]
    pub const fn name(self) -> &'a str {
        self.name
    }

    /// Gets the optional value.
    #[must_use]
    pub const fn value(self) -> Option<&'a str> {
        self.value
    }

    /// Checks if the name is the `name`, which may be any text.
    ///
    /// - The `name` is matched as it appears in the param, so it is not decoded.
    /// - The hex digits of a percent-encoded octet match in either letter case.
    pub(crate) fn is_name(self, name: &str) -> bool {
        parse::eq_ignore_octet_case(self.name, name)
    }
}

impl<'a> QueryParam<'a> {
    //! Decoding
    //!
    //! A '+' char is a space, as in the `application/x-www-form-urlencoded` format.

    /// Gets the decoded name.
    ///
    /// # Errors
    /// - [Error::InvalidUtf8] if the decoded name is not valid UTF-8.
    pub fn decoded_name(self) -> Result<Cow<'a, str>, Error> {
        form_decode(self.name)
    }

    /// Gets the optional decoded value.
    ///
    /// # Errors
    /// - [Error::InvalidUtf8] if the decoded value is not valid UTF-8.
    pub fn decoded_value(self) -> Result<Option<Cow<'a, str>>, Error> {
        self.value.map(form_decode).transpose()
    }

    /// Checks if the decoded name is the `name`.
    ///
    /// A name that does not decode to valid UTF-8 is never the `name`.
    pub(crate) fn is_decoded_name(self, name: &str) -> bool {
        self.decoded_name().is_ok_and(|decoded| decoded == name)
    }
}

impl<'a> QueryParam<'a> {
    //! Formatting
    //!
    //! The name & value are separate strings, so these write the joined param without building it.

    /// Writes the `s` to `f` with the escapes of the `str` debug output, without the quotes.
    fn write_escaped(f: &mut Formatter<'_>, s: &str) -> core::fmt::Result {
        for c in s.chars() {
            // The `str` debug output leaves the '\'' char as it is, which `escape_debug` does not.
            if c == '\'' {
                f.write_char(c)?;
            } else {
                write!(f, "{}", c.escape_debug())?;
            }
        }
        Ok(())
    }

    /// Writes the `name` & `value` joined by an '=' char to `f`, as `Formatter::pad` would.
    fn pad_joined(f: &mut Formatter<'_>, name: &str, value: &str) -> core::fmt::Result {
        let len: usize = name.chars().count() + 1 + value.chars().count();
        let len: usize = f.precision().map_or(len, |precision| precision.min(len));
        let padding: usize = f.width().map_or(0, |width| width.saturating_sub(len));
        let before: usize = match f.align() {
            Some(Alignment::Right) => padding,
            Some(Alignment::Center) => padding / 2,
            Some(Alignment::Left) | None => 0,
        };

        let fill: char = f.fill();
        (0..before).try_for_each(|_| f.write_char(fill))?;
        name.chars()
            .chain(once('='))
            .chain(value.chars())
            .take(len)
            .try_for_each(|c| f.write_char(c))?;
        (before..padding).try_for_each(|_| f.write_char(fill))
    }
}

impl<'a> Debug for QueryParam<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        let Some(value) = self.value else {
            return Debug::fmt(self.name, f);
        };
        f.write_char('"')?;
        Self::write_escaped(f, self.name)?;
        f.write_char('=')?;
        Self::write_escaped(f, value)?;
        f.write_char('"')
    }
}

impl<'a> Display for QueryParam<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        let Some(value) = self.value else {
            return f.pad(self.name);
        };
        if f.width().is_none() && f.precision().is_none() {
            write!(f, "{}={}", self.name, value)
        } else {
            Self::pad_joined(f, self.name, value)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Error::InvalidUtf8;
    use crate::{Error, QueryParam};
    use std::borrow::Cow;
    use std::fmt::Display;

    /// `(name, value)`
    type ParamParts<'a> = (&'a str, Option<&'a str>);

    #[test]
    fn is_valid() {
        let test_cases: &[(&str, bool)] = &[
            ("", true),
            ("name", true),
            ("name=value", true),
            ("name=", true),
            ("=value", true),
            ("=", true),
            // Only the first '=' char is a separator, so a value may contain more.
            ("name=val=ue", true),
            ("-._~!$'()*+,;:@/?=-._~!$'()*+,;=:@/?", true),
            // A '%' char begins a percent-encoded octet & must be followed by two hex digits.
            ("%20=%21", true),
            ("name=%41", true),
            // An excluded char is only excluded literally, percent encoded chars are valid.
            ("%26=%3D", true),
            ("%", false),
            ("a=%2", false),
            ("%zz=b", false),
            ("name=%2g", false),
            // The '&' char ends the param & the '#' char is not a query char.
            ("na&me", false),
            ("name=val&ue", false),
            ("na#me", false),
            ("name=val#ue", false),
            ("na<me", false),
            ("name=val[ue", false),
            ("na me", false),
            ("na\u{0}me", false),
            ("na\u{4f60}me", false),
            ("name=val\u{4f60}ue", false),
        ];

        for (param, expected) in test_cases {
            let result: bool = QueryParam::is_valid(param);
            assert_eq!(result, *expected, "param={}", param);
        }
    }

    #[test]
    fn new() {
        let test_cases: &[(&str, ParamParts)] = &[
            ("name", ("name", None)),
            ("name=", ("name", Some(""))),
            ("name=value", ("name", Some("value"))),
            ("name=val=ue", ("name", Some("val=ue"))),
            ("=value", ("", Some("value"))),
            ("=", ("", Some(""))),
            ("", ("", None)),
        ];

        for (input, expected) in test_cases {
            let param: QueryParam = QueryParam::new(input).unwrap();
            assert_eq!((param.name, param.value), *expected, "input={}", input);

            let param: QueryParam = unsafe { QueryParam::new_unchecked(input) };
            assert_eq!((param.name, param.value), *expected, "input={}", input);
        }
    }

    #[test]
    fn from_parts() {
        // The name can't have a '=' char, which `new` splits at, so it is only checked here.
        let test_cases: &[(ParamParts, bool)] = &[
            (("a", None), true),
            (("a", Some("b=c")), true),
            (("%3D", Some("%26")), true),
            (("a=b", None), false),
            (("a&b", None), false),
            (("a", Some("b&c")), false),
            (("a b", None), false),
            (("a", Some("%zz")), false),
        ];
        for ((name, value), expected) in test_cases {
            let result: bool = QueryParam::from_parts(name, *value).is_ok();
            assert_eq!(result, *expected, "name={} value={:?}", name, value);
            let is_valid: bool =
                QueryParam::is_valid_name(name) && value.is_none_or(QueryParam::is_valid_value);
            assert_eq!(is_valid, *expected, "name={} value={:?}", name, value);
        }
    }

    #[test]
    fn decoded() {
        type Decoded<'a> = (Result<&'a str, Error>, Result<Option<&'a str>, Error>);
        let test_cases: &[(&str, Decoded)] = &[
            ("name", (Ok("name"), Ok(None))),
            ("name=", (Ok("name"), Ok(Some("")))),
            ("name=value", (Ok("name"), Ok(Some("value")))),
            ("a%20b=c%20d", (Ok("a b"), Ok(Some("c d")))),
            ("%3D=%26", (Ok("="), Ok(Some("&")))),
            // A '+' char is a space, but a `%2B` octet is a '+' char.
            ("a+b=rust+%26+cargo", (Ok("a b"), Ok(Some("rust & cargo")))),
            ("a%2Bb=1%2B1", (Ok("a+b"), Ok(Some("1+1")))),
            // The name & value are decoded on their own, so one can fail without the other.
            ("%FF=ok", (Err(InvalidUtf8), Ok(Some("ok")))),
            ("ok=%FF", (Ok("ok"), Err(InvalidUtf8))),
            ("%FF", (Err(InvalidUtf8), Ok(None))),
        ];
        for (input, (name, value)) in test_cases {
            let param: QueryParam = QueryParam::new(input).unwrap();

            let result: Result<Cow<str>, Error> = param.decoded_name();
            assert_eq!(result.as_deref(), name.as_deref(), "input={}", input);

            let result: Result<Option<Cow<str>>, Error> = param.decoded_value();
            let result: Result<Option<&str>, Error> =
                result.as_ref().map(|v| v.as_deref()).map_err(|e| *e);
            assert_eq!(result, *value, "input={}", input);
        }
    }

    #[test]
    fn display() {
        let test_cases: &[(ParamParts, &str)] = &[
            (("name", None), "name"),
            (("name", Some("")), "name="),
            (("name", Some("value")), "name=value"),
            (("name", Some("val=ue")), "name=val=ue"),
            (("", Some("value")), "=value"),
            (("", Some("")), "="),
            (("", None), ""),
        ];
        for ((name, value), expected) in test_cases {
            let param: QueryParam = QueryParam::from_parts(name, *value).unwrap();
            let result: String = param.to_string();
            assert_eq!(result, *expected, "name={} value={:?}", name, value);
        }
    }

    #[test]
    fn display_padded() {
        // The padded output must match `Formatter::pad` on the joined string for every option.
        type Format = fn(&dyn Display, usize, usize) -> String;
        let formats: &[(&str, Format)] = &[
            ("default", |d, w, p| format!("{:w$.p$}", d)),
            ("left", |d, w, p| format!("{:<w$.p$}", d)),
            ("right", |d, w, p| format!("{:>w$.p$}", d)),
            ("center", |d, w, p| format!("{:*^w$.p$}", d)),
            ("zero", |d, w, p| format!("{:0w$.p$}", d)),
            ("width", |d, w, _| format!("{:>w$}", d)),
            ("precision", |d, _, p| format!("{:.p$}", d)),
        ];
        let test_cases: &[ParamParts] = &[
            ("name", Some("value")),
            ("name", Some("")),
            ("", Some("value")),
            ("", Some("")),
            ("name", None),
        ];
        for (name, value) in test_cases {
            let param: QueryParam = QueryParam::from_parts(name, *value).unwrap();
            let joined: String = param.to_string();
            for (format_name, format) in formats {
                for (width, precision) in (0..14).flat_map(|w| (0..14).map(move |p| (w, p))) {
                    assert_eq!(
                        format(&param, width, precision),
                        format(&joined, width, precision),
                        "param={} format={} width={} precision={}",
                        joined,
                        format_name,
                        width,
                        precision
                    );
                }
            }
        }
    }

    #[test]
    fn debug() {
        // The output must match the `str` debug output of the joined string, escapes included.
        let test_cases: &[ParamParts] = &[
            ("name", None),
            ("name", Some("")),
            ("name", Some("value")),
            ("", Some("")),
            ("it's", Some("it's")),
            // An invalid param can only come from an unchecked constructor, but must stay readable.
            ("a\"b", Some("c\\d")),
            ("a\nb", Some("\u{0}\u{301}\u{4f60}")),
            ("a\"b", None),
        ];
        for (name, value) in test_cases {
            let param: QueryParam = QueryParam {
                name,
                value: *value,
            };
            let expected: String = format!("{:?}", param.to_string());
            let result: String = format!("{:?}", param);
            assert_eq!(result, expected, "name={:?} value={:?}", name, value);
        }
    }
}
