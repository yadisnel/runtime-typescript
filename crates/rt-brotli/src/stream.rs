//! The streaming interface over the imported decoder and encoder.

use std::fmt;

use crate::alloc::StandardAlloc;
use crate::decompress::{BrotliDecompressStream, BrotliResult, BrotliState};
use crate::enc::backward_references::BrotliEncoderMode;
use crate::enc::encode::{BrotliEncoderOperation, BrotliEncoderStateStruct};

/// The best and slowest quality of a [`Compressor`].
pub const MAX_QUALITY: u8 = 11;

/// The window sizes a [`Compressor`] takes, as powers of two.
pub const WINDOW_BITS: std::ops::RangeInclusive<u8> = 10..=24;

/// Window of [`compress`]: 4 MiB, the one of the reference tool.
const DEFAULT_WINDOW_BITS: u8 = 22;

/// Bytes the decoder and the encoder produce per step.
const STEP: usize = 16 * 1024;

/// Why a stream cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrotliError {
    /// The stream is not valid brotli.
    Corrupt,
    /// The output is larger than the limit.
    TooLarge,
    /// The input ended before the stream.
    Truncated,
}

impl fmt::Display for BrotliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Corrupt => "invalid brotli stream",
            Self::TooLarge => "brotli output above the limit",
            Self::Truncated => "incomplete brotli stream",
        })
    }
}

impl std::error::Error for BrotliError {}

/// What [`Decompressor::feed`] needs to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// More input.
    NeedInput,
    /// Room: it stopped at the output that the call asked for, and may have more without any input.
    MoreOutput,
    /// Nothing: the stream ended.
    Done,
}

/// Streaming decoder of one brotli stream.
pub struct Decompressor {
    state: BrotliState<StandardAlloc, StandardAlloc, StandardAlloc>,
    left: u64,
    result: Result<Status, BrotliError>,
}

impl Decompressor {
    /// Decoder that fails when the output exceeds `limit` bytes. It refuses the large windows that RFC 7932 does not
    /// have, so it never keeps more than 16 MiB of output.
    #[must_use]
    pub fn new(limit: u64) -> Self {
        let state = BrotliState::new(StandardAlloc {}, StandardAlloc {}, StandardAlloc {});
        Self { state, left: limit, result: Ok(Status::NeedInput) }
    }

    /// Whether the stream ended.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.result == Ok(Status::Done)
    }

    /// Reads `input` and appends what it decodes to `out`. Returns the bytes of `input` it took, all of them unless the
    /// stream ends before, and whether it ended.
    ///
    /// # Errors
    ///
    /// [`BrotliError::Corrupt`] for an invalid stream and [`BrotliError::TooLarge`] when the output exceeds the limit.
    /// Every later call gives the same error.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(usize, Status), BrotliError> {
        self.feed_part(input, usize::MAX, out)
    }

    /// As [`Self::feed`], but it stops with [`Status::MoreOutput`] when it added `most` bytes to `out`, or up to a step
    /// of 16 KiB more. A few bytes of input may give millions.
    ///
    /// # Errors
    ///
    /// As [`Self::feed`].
    pub fn feed_part(&mut self, input: &[u8], most: usize, out: &mut Vec<u8>) -> Result<(usize, Status), BrotliError> {
        let mut taken = 0;
        if matches!(self.result, Ok(Status::NeedInput | Status::MoreOutput)) {
            self.result = self.decode(input, &mut taken, most, out);
        }
        self.result.map(|status| (taken, status))
    }

    fn decode(
        &mut self,
        input: &[u8],
        taken: &mut usize,
        most: usize,
        out: &mut Vec<u8>,
    ) -> Result<Status, BrotliError> {
        let start = out.len();
        let mut available_in = input.len();
        let mut step = [0; STEP];
        loop {
            let mut available_out = STEP;
            let mut written = 0;
            let result = BrotliDecompressStream(
                &mut available_in,
                taken,
                input,
                &mut available_out,
                &mut written,
                &mut step,
                &mut 0,
                &mut self.state,
            );
            self.left = self.left.checked_sub(written as u64).ok_or(BrotliError::TooLarge)?;
            out.extend_from_slice(&step[..written]);
            match result {
                BrotliResult::ResultSuccess => return Ok(Status::Done),
                // With the step full there may be more output waiting.
                BrotliResult::NeedsMoreInput if available_out > 0 => return Ok(Status::NeedInput),
                BrotliResult::NeedsMoreInput | BrotliResult::NeedsMoreOutput if out.len() - start >= most => {
                    return Ok(Status::MoreOutput);
                }
                BrotliResult::NeedsMoreInput | BrotliResult::NeedsMoreOutput => {}
                BrotliResult::ResultFailure => return Err(BrotliError::Corrupt),
            }
        }
    }
}

impl fmt::Debug for Decompressor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decompressor").field("left", &self.left).field("result", &self.result).finish_non_exhaustive()
    }
}

/// The greatest quality of an encoder that goes on with a stream: those over it always use the static dictionary.
const MAX_FOLLOWING: u8 = 9;

/// Streaming encoder of one brotli stream. The same input in the same pieces gives the same bytes on every machine.
pub struct Compressor {
    state: BrotliEncoderStateStruct<StandardAlloc>,
}

impl Compressor {
    /// Encoder with a quality from 0 to [`MAX_QUALITY`] and a window of 2 to the power of `window_bits` bytes, in
    /// [`WINDOW_BITS`]; a value outside takes the nearest one.
    #[must_use]
    pub fn new(quality: u8, window_bits: u8) -> Self {
        let mut state = BrotliEncoderStateStruct::new(StandardAlloc {});
        state.params.quality = i32::from(quality.min(MAX_QUALITY));
        state.params.lgwin = i32::from(window_bits.clamp(*WINDOW_BITS.start(), *WINDOW_BITS.end()));
        Self { state }
    }

    /// Encoder that goes on with the stream of another one after its [`Self::flush`], in another process or later. Its
    /// quality is 9 at most and its window is not greater than that of the first; `before` is the input so far.
    #[must_use]
    pub fn following(quality: u8, window_bits: u8, before: &[u8]) -> Self {
        let mut encoder = Self::new(quality.min(MAX_FOLLOWING), window_bits);
        let last = |place: usize| before.len().checked_sub(place).map_or(0, |at| before[at]);
        encoder.state.follow([last(2), last(1)]);
        encoder
    }

    /// Tells the encoder how much input it will get, before the first piece: it chooses better with it.
    pub fn set_size_hint(&mut self, bytes: usize) {
        self.state.params.size_hint = bytes;
    }

    /// Tells the encoder, before the first piece, that the input is a font (the transformed tables of WOFF2).
    pub fn set_font_mode(&mut self) {
        self.state.params.mode = BrotliEncoderMode::BROTLI_MODE_FONT;
    }

    /// Compresses a piece, appending to `out` what is ready.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) {
        self.run(BrotliEncoderOperation::BROTLI_OPERATION_PROCESS, input, out);
    }

    /// Writes everything it has, so that a decoder can give all the input so far.
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        self.run(BrotliEncoderOperation::BROTLI_OPERATION_FLUSH, &[], out);
    }

    /// Ends the stream.
    pub fn finish(mut self, out: &mut Vec<u8>) {
        self.run(BrotliEncoderOperation::BROTLI_OPERATION_FINISH, &[], out);
    }

    fn run(&mut self, operation: BrotliEncoderOperation, input: &[u8], out: &mut Vec<u8>) {
        let mut available_in = input.len();
        let mut taken = 0;
        let mut step = [0; STEP];
        loop {
            let mut available_out = STEP;
            let mut written = 0;
            // It fails only without memory, which the global allocator reports by itself, or when the operations come
            // in a wrong order, which this interface does not allow.
            let going = self.state.compress_stream(
                operation,
                &mut available_in,
                input,
                &mut taken,
                &mut available_out,
                &mut step,
                &mut written,
                &mut None,
            );
            out.extend_from_slice(&step[..written]);
            debug_assert!(going, "the encoder refused an operation");
            if !going || (available_in == 0 && !self.state.has_more_output()) {
                return;
            }
        }
    }
}

impl fmt::Debug for Compressor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Compressor").finish_non_exhaustive()
    }
}

/// Compresses `data` with a quality from 0 to [`MAX_QUALITY`].
#[must_use]
pub fn compress(data: &[u8], quality: u8) -> Vec<u8> {
    let mut encoder = Compressor::new(quality, DEFAULT_WINDOW_BITS);
    encoder.set_size_hint(data.len());
    let mut out = Vec::new();
    encoder.feed(data, &mut out);
    encoder.finish(&mut out);
    out
}

/// Decompresses a complete stream of at most `limit` bytes of output; whatever follows it is an error.
///
/// # Errors
///
/// As [`Decompressor::feed`], [`BrotliError::Truncated`] when the data ends before the stream and
/// [`BrotliError::Corrupt`] when it goes on after it.
pub fn decompress(data: &[u8], limit: u64) -> Result<Vec<u8>, BrotliError> {
    let mut out = Vec::new();
    match Decompressor::new(limit).feed(data, &mut out)? {
        (taken, Status::Done) if taken == data.len() => Ok(out),
        (_, Status::Done) => Err(BrotliError::Corrupt),
        (_, Status::NeedInput | Status::MoreOutput) => Err(BrotliError::Truncated),
    }
}
