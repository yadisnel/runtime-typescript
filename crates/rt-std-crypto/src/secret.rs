//! Secret bytes (046 FR-003).

use std::fmt;
use std::ops::Deref;

use rt_crypto::ct::ct_eq;

/// Bytes that are overwritten when they are dropped, and that `Debug` does not show.
#[derive(Clone)]
pub struct Secret(Vec<u8>);

impl Secret {
    /// Overwrites the bytes with zeros.
    pub fn wipe(&mut self) {
        self.0.fill(0);
        // The compiler takes the zeros as read, so it cannot leave them out.
        std::hint::black_box(&self.0);
    }
}

impl From<Vec<u8>> for Secret {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl Deref for Secret {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({} bytes)", self.0.len())
    }
}

/// In constant time.
impl PartialEq for Secret {
    fn eq(&self, other: &Self) -> bool {
        constant_time_equal(self, other)
    }
}

impl Eq for Secret {}

impl Drop for Secret {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// Whether `a` and `b` are equal, in a time that depends on their lengths only.
#[must_use]
pub fn constant_time_equal(a: &[u8], b: &[u8]) -> bool {
    ct_eq(a, b)
}
