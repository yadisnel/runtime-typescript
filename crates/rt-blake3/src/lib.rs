//! BLAKE3 for rt (D-060): the reference implementation of the BLAKE3 team, as their repository holds it at 1.8.9,
//! behind a one-call [`hash`]. It hashes, hashes with a key, derives keys and gives output of any length; 046 adds the
//! optimized paths, checked against this one.

#![forbid(unsafe_code)]

mod reference_impl;

pub use reference_impl::Hasher;

/// The length of a hash in bytes.
pub const OUT_LEN: usize = 32;
/// The length of a key in bytes.
pub const KEY_LEN: usize = 32;

/// The 32-byte BLAKE3 hash of `input`.
#[must_use]
pub fn hash(input: &[u8]) -> [u8; OUT_LEN] {
    let mut hasher = Hasher::new();
    hasher.update(input);
    let mut out = [0; OUT_LEN];
    hasher.finalize(&mut out);
    out
}
