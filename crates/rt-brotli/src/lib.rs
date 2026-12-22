//! Brotli (RFC 7932): the `brotli` compressor 9.1.6 and its decoder, with a streaming interface.
//!
//! [`Compressor`] and [`Decompressor`] take input in pieces of any size and append what they produce to a vector. The
//! decoder has a limit on its output and keeps at most the window the stream declares, 16 MiB.
//!
//! ```
//! let text = b"hello hello hello hello, world".repeat(10);
//! let packed = rt_brotli::compress(&text, 9);
//! assert!(packed.len() < text.len());
//! assert_eq!(rt_brotli::decompress(&packed, 1_000)?, text);
//! # Ok::<(), rt_brotli::BrotliError>(())
//! ```
#![forbid(unsafe_code)]

mod alloc;
mod decompress;
mod enc;
mod memory;
mod stream;

pub use stream::{BrotliError, Compressor, Decompressor, MAX_QUALITY, Status, WINDOW_BITS, compress, decompress};
