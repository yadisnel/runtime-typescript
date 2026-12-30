//! Zstandard, written from RFC 8878: frames, skippable frames, raw, RLE and compressed blocks,
//! Huffman literals, FSE sequences with repeat offsets and the XXH64 content checksum. A frame that
//! names a dictionary is refused ([`crate::Error::Unsupported`]).
//!
//! The encoder writes one frame with its content size and checksum; each block finds matches
//! with a hash table, keeps its literals raw and codes its sequences with the predefined
//! distributions, and is stored raw when that is not shorter.

mod bits;
mod encode;
mod frame;
mod fse;
mod huffman;
mod sequences;
mod stream;
mod xxhash;

pub use encode::compress;
pub use frame::decompress;
pub use stream::Encoder;
