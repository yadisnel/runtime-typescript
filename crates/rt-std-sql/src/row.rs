//! A row as it came.

use std::ops::Range;

/// The bytes of a row, and where each value is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    bytes: Vec<u8>,
    places: Vec<Option<Range<usize>>>,
}

impl Row {
    /// A row with its values in these places, or `None` for `NULL`.
    pub(crate) fn new(bytes: Vec<u8>, places: Vec<Option<Range<usize>>>) -> Self {
        Self { bytes, places }
    }

    /// How many values it has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// Whether it has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// The bytes of a value, or `None` for `NULL`.
    #[must_use]
    pub fn get(&self, at: usize) -> Option<&[u8]> {
        self.bytes.get(self.places.get(at)?.clone()?)
    }
}
