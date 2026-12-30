//! The formats of `CompressionStream` and `DecompressionStream`, a chunk at a time.

use std::fmt;

use rt_brotli::{Compressor, Decompressor};
use rt_deflate::gzip::{GzipDecoder, GzipEncoder};
use rt_deflate::zlib::{ZlibDecoder, ZlibEncoder};
use rt_deflate::{Deflater, Inflater, Status};

/// The level when nobody says one: that of zlib. Brotli has two more than 9, which take many times longer for a few bytes
/// less.
const LEVEL: u8 = 6;
/// The window of brotli, 4 MiB, as a power of two.
const WINDOW_BITS: u8 = 22;

/// What a stream is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// RFC 7932.
    Brotli,
    /// RFC 1950, which the web calls `deflate`.
    Zlib,
    /// RFC 1951.
    Deflate,
    /// RFC 1952.
    Gzip,
}

impl Format {
    /// The formats, in the order of their numbers in `std/web/compression.ts`.
    pub const ALL: [Self; 4] = [Self::Brotli, Self::Zlib, Self::Deflate, Self::Gzip];
}

/// The input is no stream of its format, goes on after its end or ends before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the compressed data is not valid")
    }
}

impl std::error::Error for Malformed {}

/// Compresses a stream.
#[derive(Debug)]
pub enum Encoder {
    /// See [`Format::Brotli`]. None when it ended.
    Brotli(Option<Box<Compressor>>),
    /// See [`Format::Zlib`].
    Zlib(ZlibEncoder),
    /// See [`Format::Deflate`].
    Deflate(Deflater),
    /// See [`Format::Gzip`].
    Gzip(GzipEncoder),
}

impl Encoder {
    /// An encoder of `format` with no input yet.
    #[must_use]
    pub fn new(format: Format) -> Self {
        Self::with_level(format, LEVEL)
    }

    /// The same with a level from 1, which is the fastest, to 9, which writes the fewest bytes.
    #[must_use]
    pub fn with_level(format: Format, level: u8) -> Self {
        match format {
            Format::Brotli => Self::Brotli(Some(Box::new(Compressor::new(level, WINDOW_BITS)))),
            Format::Zlib => Self::Zlib(ZlibEncoder::new(level)),
            Format::Deflate => Self::Deflate(Deflater::new(level)),
            Format::Gzip => Self::Gzip(GzipEncoder::new(level)),
        }
    }

    /// One that goes on with a stream of `format` that another one flushed after `before`; nothing for a format without it.
    #[must_use]
    pub fn following(format: Format, before: &[u8]) -> Option<Self> {
        match format {
            Format::Brotli => Some(Self::Brotli(Some(Box::new(Compressor::following(LEVEL, WINDOW_BITS, before))))),
            Format::Gzip => Some(Self::Gzip(GzipEncoder::following(LEVEL, before))),
            Format::Zlib | Format::Deflate => None,
        }
    }

    /// Compresses `input`, and adds to `out` what is ready.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) {
        match self {
            Self::Brotli(encoder) => {
                if let Some(encoder) = encoder {
                    encoder.feed(input, out);
                }
            }
            Self::Zlib(encoder) => encoder.feed(input, out),
            Self::Deflate(encoder) => encoder.feed(input, out),
            Self::Gzip(encoder) => encoder.feed(input, out),
        }
    }

    /// Writes all that a decoder needs to give the input so far.
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        match self {
            Self::Brotli(encoder) => {
                if let Some(encoder) = encoder {
                    encoder.flush(out);
                }
            }
            Self::Zlib(encoder) => encoder.flush(out),
            Self::Deflate(encoder) => encoder.flush(out),
            Self::Gzip(encoder) => encoder.flush(out),
        }
    }

    /// Ends the stream. Nothing goes after it.
    pub fn finish(&mut self, out: &mut Vec<u8>) {
        match self {
            Self::Brotli(encoder) => {
                if let Some(encoder) = encoder.take() {
                    encoder.finish(out);
                }
            }
            Self::Zlib(encoder) => encoder.finish(out),
            Self::Deflate(encoder) => encoder.finish(out),
            Self::Gzip(encoder) => encoder.finish(out),
        }
    }
}

#[derive(Debug)]
enum Reader {
    Brotli(Box<Decompressor>),
    Zlib(ZlibDecoder),
    Deflate(Inflater),
    Gzip(GzipDecoder),
}

/// Decompresses a stream.
#[derive(Debug)]
pub struct Decoder {
    reader: Reader,
    is_done: bool,
}

impl Decoder {
    /// A decoder of `format` with no input yet.
    #[must_use]
    pub fn new(format: Format) -> Self {
        let reader = match format {
            Format::Brotli => Reader::Brotli(Box::new(Decompressor::new(u64::MAX))),
            Format::Zlib => Reader::Zlib(ZlibDecoder::new()),
            Format::Deflate => Reader::Deflate(Inflater::new()),
            Format::Gzip => Reader::Gzip(GzipDecoder::new()),
        };
        Self { reader, is_done: false }
    }

    /// Decompresses `input`, and adds to `out` what it gives.
    ///
    /// # Errors
    ///
    /// [`Malformed`]. When the input goes on after the end of the stream, `out` has the end of the stream.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), Malformed> {
        if self.is_done {
            return if input.is_empty() { Ok(()) } else { Err(Malformed) };
        }
        let (taken, left) = match &mut self.reader {
            Reader::Brotli(reader) => {
                let (taken, status) = reader.feed(input, out).map_err(|_| Malformed)?;
                self.is_done = status == rt_brotli::Status::Done;
                (taken, 0)
            }
            Reader::Zlib(reader) => {
                let (taken, status) = reader.feed(input, out).map_err(|_| Malformed)?;
                self.is_done = status == Status::Done;
                (taken, 0)
            }
            Reader::Deflate(reader) => {
                let (taken, status) = reader.feed(input, out).map_err(|_| Malformed)?;
                self.is_done = status == Status::Done;
                (taken, reader.take_trailing().len())
            }
            Reader::Gzip(reader) => {
                let (taken, status) = reader.feed_member(input, out).map_err(|_| Malformed)?;
                self.is_done = status == Status::Done;
                (taken, 0)
            }
        };
        if self.is_done && (taken < input.len() || left > 0) { Err(Malformed) } else { Ok(()) }
    }

    /// Ends the input.
    ///
    /// # Errors
    ///
    /// [`Malformed`] when the stream did not end.
    pub fn finish(&self) -> Result<(), Malformed> {
        if self.is_done { Ok(()) } else { Err(Malformed) }
    }
}
