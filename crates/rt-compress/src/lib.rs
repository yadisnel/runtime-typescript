//! Zstandard (RFC 8878) without dependencies, for the `zstd` content coding of HTTP.
//!
//! The decoder takes the most bytes it may produce and stops with an error when a frame passes
//! them, so a hostile input cannot make the caller hold more than the limit it gives.
//!
//! ```
//! use rt_compress::zstd;
//!
//! let data = b"hello hello hello hello, world".repeat(10);
//! assert_eq!(zstd::decompress(&zstd::compress(&data), 1 << 20).expect("a frame"), data);
//! ```
#![cfg_attr(coverage, feature(coverage_attribute))]
#![forbid(unsafe_code)]

use std::fmt;

pub mod zstd;

/// Why a compressed stream could not be decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The input ends in the middle of a stream.
    Truncated,
    /// The stream breaks a rule of its format; the text names it.
    Corrupt(&'static str),
    /// The output would exceed the limit the caller gave.
    TooLarge,
    /// The content checksum does not match.
    Checksum,
    /// A valid feature this decoder does not take (a zstd dictionary).
    Unsupported(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Truncated => f.write_str("truncated compressed data"),
            Error::Corrupt(why) => write!(f, "corrupt compressed data: {why}"),
            Error::TooLarge => f.write_str("decompressed data exceeds the limit"),
            Error::Checksum => f.write_str("checksum mismatch in compressed data"),
            Error::Unsupported(what) => write!(f, "unsupported compressed data: {what}"),
        }
    }
}

impl std::error::Error for Error {}
