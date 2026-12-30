//! gzip wrapper (RFC 1952): header with optional fields, DEFLATE stream, CRC-32 IEEE and size
//! modulo 2^32. Accepts several members in a row (like `gzip -d`), which is what an HTTP body with
//! `Content-Encoding: gzip` may carry.

use std::fmt;

use rt_hash::Crc32;

use crate::deflate::Deflater;
use crate::gzip_header::HeaderReader;
use crate::inflate::{InflateError, Inflater, Status};

/// ISIZE of RFC 1952 (2.3.1): the length of the original data modulo 2³².
fn isize_of(len: usize) -> u32 {
    let [b0, b1, b2, b3, ..] = (len as u64).to_le_bytes();
    u32::from_le_bytes([b0, b1, b2, b3])
}

/// gzip error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GzipError {
    /// Invalid header (identification, method, reserved flags or header CRC).
    Header,
    /// Error in the DEFLATE stream.
    Inflate(InflateError),
    /// The trailer's CRC-32 or size does not match.
    Checksum,
    /// The input ended before the end of a member.
    Truncated,
}

impl fmt::Display for GzipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GzipError::Header => f.write_str("invalid gzip header"),
            GzipError::Inflate(e) => write!(f, "gzip: {e}"),
            GzipError::Checksum => f.write_str("wrong gzip CRC-32 or size"),
            GzipError::Truncated => f.write_str("incomplete gzip stream"),
        }
    }
}

impl std::error::Error for GzipError {}

impl From<InflateError> for GzipError {
    fn from(e: InflateError) -> GzipError {
        GzipError::Inflate(e)
    }
}

#[derive(Clone, Debug)]
enum Phase {
    Header(HeaderReader),
    Body,
    Trailer(Vec<u8>),
    /// Between members: another member may start.
    Between,
}

/// Streaming gzip reader (one or several members).
#[derive(Clone, Debug)]
pub struct GzipDecoder {
    phase: Phase,
    inf: Inflater,
    crc: Crc32,
    size: u32,
    limit: u64,
    total: u64,
}

impl Default for GzipDecoder {
    fn default() -> Self {
        GzipDecoder::new()
    }
}

impl GzipDecoder {
    /// Reader without an output limit.
    #[must_use]
    pub fn new() -> GzipDecoder {
        GzipDecoder::with_limit(u64::MAX)
    }

    /// Reader that fails if the total output exceeds `limit` bytes.
    #[must_use]
    pub fn with_limit(limit: u64) -> GzipDecoder {
        GzipDecoder {
            phase: Phase::Header(HeaderReader::new()),
            inf: Inflater::with_limit(limit),
            crc: Crc32::new(),
            size: 0,
            limit,
            total: 0,
        }
    }

    /// Tells whether it is between members (at the end of the input, the stream is complete).
    #[must_use]
    pub fn at_member_boundary(&self) -> bool {
        matches!(self.phase, Phase::Between)
    }

    /// Decompresses as much of `input` as it can (always consuming all of it unless it fails).
    ///
    /// # Errors
    ///
    /// [`GzipError::Header`] for an invalid header, [`GzipError::Inflate`] for a bad DEFLATE stream and
    /// [`GzipError::Checksum`] when the trailer's CRC-32 or size does not match.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), GzipError> {
        let mut pos = 0;
        loop {
            if matches!(self.phase, Phase::Between) {
                if pos == input.len() {
                    return Ok(());
                }
                self.phase = Phase::Header(HeaderReader::new());
            }
            let (used, status) = self.feed_member(&input[pos..], out)?;
            pos += used;
            if status == Status::NeedInput {
                return Ok(());
            }
        }
    }

    /// Decompresses `input` up to the end of the member. Returns the bytes of `input` that it took and whether the
    /// member ended; from then on it takes nothing.
    ///
    /// # Errors
    ///
    /// As [`GzipDecoder::feed`].
    pub fn feed_member(
        &mut self,
        input: &[u8],
        out: &mut Vec<u8>,
    ) -> Result<(usize, Status), GzipError> {
        let mut pos = 0;
        loop {
            match &mut self.phase {
                Phase::Between => return Ok((pos, Status::Done)),
                Phase::Header(header) => {
                    if pos == input.len() {
                        return Ok((pos, Status::NeedInput));
                    }
                    let (used, ended) = header.feed(&input[pos..])?;
                    pos += used;
                    if !ended {
                        return Ok((pos, Status::NeedInput));
                    }
                    let left = self.limit.saturating_sub(self.total);
                    self.inf = Inflater::with_limit(left);
                    self.crc = Crc32::new();
                    self.size = 0;
                    self.phase = Phase::Body;
                }
                Phase::Body => {
                    let start = out.len();
                    let (used, st) = self.inf.feed(&input[pos..], out)?;
                    self.crc.update(&out[start..]);
                    self.size = self.size.wrapping_add(isize_of(out.len() - start));
                    self.total += (out.len() - start) as u64;
                    pos += used;
                    if st == Status::NeedInput {
                        return Ok((pos, st));
                    }
                    self.phase = Phase::Trailer(self.inf.take_trailing());
                }
                Phase::Trailer(t) => {
                    while t.len() < 8 && pos < input.len() {
                        t.push(input[pos]);
                        pos += 1;
                    }
                    if t.len() < 8 {
                        return Ok((pos, Status::NeedInput));
                    }
                    let crc = u32::from_le_bytes([t[0], t[1], t[2], t[3]]);
                    let size = u32::from_le_bytes([t[4], t[5], t[6], t[7]]);
                    if crc != self.crc.value() || size != self.size {
                        return Err(GzipError::Checksum);
                    }
                    self.phase = Phase::Between;
                }
            }
        }
    }
}

/// Decompresses a complete gzip stream (one or several members).
///
/// # Errors
///
/// As [`GzipDecoder::feed`], and [`GzipError::Truncated`] when the data ends inside a member.
pub fn decompress(data: &[u8]) -> Result<Vec<u8>, GzipError> {
    let mut d = GzipDecoder::new();
    let mut out = Vec::new();
    d.feed(data, &mut out)?;
    if !d.at_member_boundary() {
        return Err(GzipError::Truncated);
    }
    Ok(out)
}

/// Compresses `data` into one gzip member (without name or date).
#[must_use]
pub fn compress(data: &[u8], level: u8) -> Vec<u8> {
    let mut encoder = GzipEncoder::new(level);
    let mut out = Vec::new();
    encoder.feed(data, &mut out);
    encoder.finish(&mut out);
    out
}

/// Streaming writer of one gzip member (without name or date).
#[derive(Debug)]
pub struct GzipEncoder {
    def: Deflater,
    crc: Crc32,
    size: u32,
    level: u8,
    header: bool,
}

impl GzipEncoder {
    /// Writer of level `level`.
    #[must_use]
    pub fn new(level: u8) -> GzipEncoder {
        GzipEncoder { def: Deflater::new(level), crc: Crc32::new(), size: 0, level, header: false }
    }

    /// Writer that goes on with the member of another one after its [`Self::flush`]. `before` is the data so far.
    #[must_use]
    pub fn following(level: u8, before: &[u8]) -> GzipEncoder {
        let mut encoder =
            GzipEncoder { header: true, size: isize_of(before.len()), ..GzipEncoder::new(level) };
        encoder.crc.update(before);
        encoder
    }

    fn header(&mut self, out: &mut Vec<u8>) {
        if !self.header {
            out.extend_from_slice(&[
                0x1f,
                0x8b,
                8,
                0,
                0,
                0,
                0,
                0,
                if self.level >= 9 { 2 } else { 0 },
                255,
            ]);
            self.header = true;
        }
    }

    /// Adds data.
    pub fn feed(&mut self, data: &[u8], out: &mut Vec<u8>) {
        self.header(out);
        self.crc.update(data);
        self.size = self.size.wrapping_add(isize_of(data.len()));
        self.def.feed(data, out);
    }

    /// Writes everything it has, up to a whole byte, so that a decoder can give all the input so far.
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        self.header(out);
        self.def.flush(out);
    }

    /// Finishes the member.
    pub fn finish(&mut self, out: &mut Vec<u8>) {
        self.header(out);
        self.def.finish(out);
        out.extend_from_slice(&self.crc.value().to_le_bytes());
        out.extend_from_slice(&self.size.to_le_bytes());
    }
}
