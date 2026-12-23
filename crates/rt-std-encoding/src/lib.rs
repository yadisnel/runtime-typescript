//! The native part of `rt:encoding` (027): base64, base32 and hexadecimal (RFC 4648), and the base32 of Crockford.
//!
//! The encoders and decoders work on blocks with the vector instructions of the processor, and the code without them does
//! the rest: the last bytes, the padding, the characters that are skipped and the place of an error.
//!
//! ```
//! use rt_std_encoding::{Base64, base64, hex};
//!
//! let standard = Base64 { url: false, strict: false };
//! assert_eq!(base64::encode(b"fooba", false, true), b"Zm9vYmE=");
//! assert_eq!(base64::decode(b"Zm9v\nYmE=", standard).as_deref(), Ok(&b"fooba"[..]));
//! let error = hex::decode(b"0fxx").unwrap_err();
//! assert_eq!((error.code(), error.at), ("ERR_HEX", 2));
//! ```
#![deny(unsafe_code)]

mod arch;
pub mod base32;
pub mod base64;
mod error;
mod groups;
pub mod hex;
pub mod into;

pub use base32::Alphabet;
pub use base64::Options as Base64;
pub use error::{Format, Malformed};
pub use into::{LastChunk, Progress};
