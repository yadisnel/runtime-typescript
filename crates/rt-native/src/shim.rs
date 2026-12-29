//! What the shims of `rt::export` call (`contracts/ffi-calls.md`). No author calls it.

mod jobs;
mod memory;
mod thrown;
mod values;

/// The two ways to find the code of an error. A shim imports both, and uses one.
pub mod codes {
    pub use super::thrown::{WithCode, WithoutCode};
}

pub use jobs::{Job, Outcome, Table, Waking, blocking, future, start};
pub use memory::{bytes, bytes_mut, give_bytes, give_text, text};
pub use thrown::{NATIVE, NATIVE_PANIC, Thrown, Told, guarded};
pub use values::{Reader, Value, decoded, encoded, no_variant};
