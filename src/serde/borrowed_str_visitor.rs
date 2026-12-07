use core::fmt::{Display, Formatter};
use core::marker::PhantomData;
use serde::de::{Error, Unexpected, Visitor};

/// A serde visitor that reads a part type from a borrowed string with `TryFrom<&str>`.
///
/// - A part borrows from the input, so a string that is not borrowed from it is not read.
/// - A borrowed byte string that is UTF-8 is read as a string.
/// - No error shows the text, since a part of a URL can hold a secret like a token.
#[must_use]
pub(crate) struct BorrowedStrVisitor<'de, T> {
    expecting: &'static str,
    phantom: PhantomData<fn(&'de str) -> T>,
}

impl<T> BorrowedStrVisitor<'_, T> {
    //! Construction

    /// Creates a new [BorrowedStrVisitor] that expects the `expecting` description.
    pub(crate) const fn new(expecting: &'static str) -> Self {
        Self {
            expecting,
            phantom: PhantomData,
        }
    }
}

impl<'de, T> Visitor<'de> for BorrowedStrVisitor<'de, T>
where
    T: TryFrom<&'de str>,
    T::Error: Display,
{
    type Value = T;

    fn expecting(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.expecting)
    }

    fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        T::try_from(v).map_err(E::custom)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        let unexpected: Unexpected = Unexpected::Other("a string that is not borrowed");
        Err(E::invalid_type(unexpected, &self))
    }

    fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match core::str::from_utf8(v) {
            Ok(v) => self.visit_borrowed_str(v),
            Err(_) => {
                let unexpected: Unexpected = Unexpected::Other("a byte string that is not UTF-8");
                Err(E::invalid_value(unexpected, &self))
            }
        }
    }

    fn visit_bytes<E>(self, _: &[u8]) -> Result<Self::Value, E>
    where
        E: Error,
    {
        let unexpected: Unexpected = Unexpected::Other("a byte string that is not borrowed");
        Err(E::invalid_type(unexpected, &self))
    }
}
