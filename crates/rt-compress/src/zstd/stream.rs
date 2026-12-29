//! The encoder of a frame that comes in pieces: without its size nor a checksum, which HTTP does not need.

use crate::zstd::encode::{Coder, Extent};
use crate::zstd::frame::MAGIC;
use crate::zstd::sequences::BLOCK_MAX;

/// The window of the frame, which no match reaches past.
const WINDOW: usize = 1 << 20;
/// The descriptor of [`WINDOW`]: 2 to the power of 10 + 10 (RFC 8878, section 3.1.1.1.2).
const WINDOW_DESCRIPTOR: u8 = 10 << 3;
/// The most input that the encoder keeps for its matches. Past it, it begins again without any.
const KEPT_MAX: usize = 4 * WINDOW;

/// Streaming encoder of one frame.
#[derive(Debug, Default)]
pub struct Encoder {
    /// What the matches may refer to, and then the input that is in no block yet.
    data: Vec<u8>,
    /// Where that input begins.
    start: usize,
    coder: Coder,
    has_begun: bool,
}

impl Encoder {
    /// Compresses a piece, appending to `out` the blocks that are full.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) {
        self.begin(out);
        for piece in input.chunks(BLOCK_MAX) {
            if self.data.len() + piece.len() > KEPT_MAX {
                self.data.drain(..self.start);
                self.start = 0;
                self.coder = Coder::default();
            }
            self.data.extend_from_slice(piece);
            if self.data.len() - self.start >= BLOCK_MAX {
                self.block(self.start + BLOCK_MAX, false, out);
            }
        }
    }

    /// Writes everything it has, so that a decoder can give all the input so far.
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        self.begin(out);
        if self.start < self.data.len() {
            self.block(self.data.len(), false, out);
        }
    }

    /// Ends the frame. Nothing goes after it.
    pub fn finish(&mut self, out: &mut Vec<u8>) {
        self.begin(out);
        self.block(self.data.len(), true, out);
    }

    fn begin(&mut self, out: &mut Vec<u8>) {
        if !self.has_begun {
            out.extend_from_slice(&MAGIC.to_le_bytes());
            out.extend_from_slice(&[0, WINDOW_DESCRIPTOR]);
            self.has_begun = true;
        }
    }

    fn block(&mut self, end: usize, is_last: bool, out: &mut Vec<u8>) {
        let extent = Extent { start: self.start, end, is_last };
        self.coder.write(&self.data, extent, WINDOW, out);
        self.start = end;
    }
}
