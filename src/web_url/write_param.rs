use crate::QueryParam;
use alloc::string::String;

/// A query param that can be written into a URL.
pub(crate) trait WriteParam: Copy {
    /// Set when `write` may write a percent-encoded octet with a lowercase hex digit.
    ///
    /// The written text of such a param must have the hex digits of its octets made uppercase.
    const MAY_WRITE_LOWERCASE: bool;

    /// Gets the number of bytes that `write` appends.
    fn written_len(self) -> usize;

    /// Appends the param to the `out` string, without a separator.
    fn write(self, out: &mut String);
}

impl WriteParam for QueryParam<'_> {
    const MAY_WRITE_LOWERCASE: bool = true;

    fn written_len(self) -> usize {
        self.name().len() + self.value().map_or(0, |value| 1 + value.len())
    }

    fn write(self, out: &mut String) {
        out.push_str(self.name());
        if let Some(value) = self.value() {
            out.push('=');
            out.push_str(value);
        }
    }
}
