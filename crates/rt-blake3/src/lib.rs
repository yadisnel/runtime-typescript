//! BLAKE3 for rt (D-060, D-070): the tree of the `blake3` crate at 1.8.9 with its portable, SSE4.1 and AVX2 code and
//! its C code for NEON translated to Rust. It hashes, hashes with a key, derives keys and gives output of any length.
//! The reference implementation of the BLAKE3 team is in `tests/reference`, and the tests compare every path with it.

#![deny(unsafe_code)]

mod arch;
mod portable;
mod tree;

#[cfg(test)]
#[path = "../tests/reference/mod.rs"]
mod reference;
#[cfg(test)]
mod tests;

pub use tree::Hasher;

/// The length of a hash in bytes.
pub const OUT_LEN: usize = 32;
/// The length of a key in bytes.
pub const KEY_LEN: usize = 32;

const BLOCK_LEN: usize = 64;
const CHUNK_LEN: usize = 1024;

/// A chaining value: words inside a chunk, and bytes in little endian as the input of a parent node.
type CvWords = [u32; 8];
type CvBytes = [u8; OUT_LEN];

const IV: CvWords =
    [0x6A09_E667, 0xBB67_AE85, 0x3C6E_F372, 0xA54F_F53A, 0x510E_527F, 0x9B05_688C, 0x1F83_D9AB, 0x5BE0_CD19];

/// The order of the message words in each round.
const MSG_SCHEDULE: [[usize; 16]; 7] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8],
    [3, 4, 10, 12, 13, 2, 7, 14, 6, 5, 9, 0, 11, 15, 8, 1],
    [10, 7, 12, 9, 14, 3, 13, 15, 4, 0, 11, 2, 5, 8, 1, 6],
    [12, 13, 9, 11, 15, 10, 14, 8, 7, 2, 5, 3, 0, 1, 6, 4],
    [9, 14, 11, 5, 8, 12, 15, 1, 13, 3, 0, 10, 2, 6, 4, 7],
    [11, 15, 5, 0, 1, 9, 8, 6, 14, 10, 2, 12, 3, 4, 7, 13],
];

/// The 32-byte BLAKE3 hash of `input`.
#[must_use]
pub fn hash(input: &[u8]) -> [u8; OUT_LEN] {
    tree::hash_whole(input, arch::Platform::detect())
}

/// One block for the compression function: what the block belongs to and its place.
#[derive(Clone, Copy)]
struct Block<'a> {
    bytes: &'a [u8; BLOCK_LEN],
    len: u8,
    counter: u64,
    flags: u8,
}

/// What several inputs of the same length, chunks or parent nodes, have in common.
#[derive(Clone, Copy)]
struct Batch<'a> {
    key: &'a CvWords,
    /// The counter of the first input.
    counter: u64,
    /// 1 when each input has the next counter (chunks), 0 when all have the same (parents).
    step: u64,
    flags: u8,
    /// The flags of the first and of the last block of each input.
    start: u8,
    end: u8,
}

impl Batch<'_> {
    /// The flags of the block `at` of `count`.
    #[inline]
    fn block_flags(&self, at: usize, count: usize) -> u8 {
        let start = if at == 0 { self.start } else { 0 };
        let end = if at + 1 == count { self.end } else { 0 };
        self.flags | start | end
    }

    /// The batch of the inputs after the first `count`.
    #[inline]
    fn skip(self, count: usize) -> Self {
        Self { counter: self.counter + self.step * count as u64, ..self }
    }
}

/// The words of a counter: low and high.
#[inline]
fn counter_words(counter: u64) -> [u32; 2] {
    [counter as u32, (counter >> 32) as u32]
}

#[inline]
fn cv_bytes(cv: &CvWords) -> CvBytes {
    let mut out = [0; OUT_LEN];
    for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(cv) {
        *bytes = word.to_le_bytes();
    }
    out
}

#[inline]
fn cv_words(bytes: &CvBytes) -> CvWords {
    let mut out = [0; 8];
    for (word, bytes) in out.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    out
}
