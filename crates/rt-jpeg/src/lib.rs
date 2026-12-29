//! JPEG: a decoder and an encoder.
//! The decoder reads the sequential and the progressive processes of Huffman, with samples of 8 bits.

#![forbid(unsafe_code)]

pub use decoder::{ColorTransform, Decoder, ImageInfo, PixelFormat};
pub use encoder::{BEST, encode};
pub use error::{Error, UnsupportedFeature};
pub use parser::CodingProcess;

use std::io;

mod decoder;
mod encoder;
mod error;
mod huffman;
mod idct;
mod marker;
mod parser;
mod tables;
mod upsampler;
mod worker;

fn read_u8<R: io::Read>(reader: &mut R) -> io::Result<u8> {
    let mut buf = [0];
    reader.read_exact(&mut buf)?;
    Ok(buf[0])
}

fn read_u16_from_be<R: io::Read>(reader: &mut R) -> io::Result<u16> {
    let mut buf = [0, 0];
    reader.read_exact(&mut buf)?;
    Ok(u16::from_be_bytes(buf))
}
