//! The decoder: `brotli-decompressor` 6.4.2, without its C interface and its adapters of readers and writers.

mod bit_reader;
mod context;
mod decode;
pub(crate) mod dictionary;
mod huffman;
mod prefix;
mod state;
#[cfg(test)]
mod test;
pub(crate) mod transform;

pub(crate) use decode::*;

pub(crate) use state::BrotliState;
