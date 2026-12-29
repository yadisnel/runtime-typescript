//! Decoding and Encoding of WebP Images

#![forbid(unsafe_code)]

pub use decoder::{DecodingError, LoopCount, UpsamplingMethod, WebPDecodeOptions, WebPDecoder};
pub use encoder::{ColorType, EncodingError, WebPEncoder};
pub use lossless::EncoderParams;

mod alpha_blending;
mod bytes;
mod decoder;
mod encoder;
mod extended;
mod lossless;
mod lossy;
