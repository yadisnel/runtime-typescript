//! What a Rust crate needs to be imported from a program of rt (060).
//!
//! Put `#[rt::export]` on a function, a struct or an enum. The program imports it from `crate:<name>`, with the types of
//! `contracts/ffi-types.md`.
#![deny(unsafe_code)]

#[doc(hidden)]
pub mod shim;

use std::ops::Deref;

pub use rt_export::export;

/// The bytes that a function gives or takes, `Bytes` in the program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bytes(Vec<u8>);

impl From<Vec<u8>> for Bytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl From<Bytes> for Vec<u8> {
    fn from(bytes: Bytes) -> Self {
        bytes.0
    }
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

/// An error with the `code` that the program reads. An exported function whose error has none throws `ERR_NATIVE`.
pub trait ErrorCode {
    /// The code, such as `ERR_IMAGE_TOO_LARGE`.
    fn code(&self) -> &str;
}
