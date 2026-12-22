//! What an allocation without memory gives (FR-012). `rt-abi` turns it into a `RangeError` of the request, or into the
//! end of the process outside one.

use std::fmt;

/// No memory within the core's limit, also after a full collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfMemory {
    /// The bytes that were asked for.
    pub size: usize,
}

impl OutOfMemory {
    /// The `code` of its `RangeError` (005).
    pub const CODE: &'static str = "ERR_OUT_OF_MEMORY";
}

impl fmt::Display for OutOfMemory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: the core has no memory for {} bytes", Self::CODE, self.size)
    }
}

impl std::error::Error for OutOfMemory {}
