//! The memory of Argon2id and the order in which it is filled (RFC 9106, sections 3.2 to 3.6).

use crate::blake2b::STEPS;
use crate::{Error, Params, TYPE};

/// The length of a block in bytes and in words.
pub const BLOCK_LEN: usize = 1024;
const WORDS: usize = BLOCK_LEN / 8;
/// The slices of a pass. A lane only reads the finished slices of the others.
const SLICES: usize = 4;

/// A block of the memory.
#[derive(Clone, Copy)]
pub struct Block([u64; WORDS]);

impl Block {
    const ZERO: Self = Self([0; WORDS]);

    pub fn from_bytes(bytes: &[u8; BLOCK_LEN]) -> Self {
        let mut out = Self::ZERO;
        for (word, bytes) in out.0.iter_mut().zip(bytes.as_chunks().0) {
            *word = u64::from_le_bytes(*bytes);
        }
        out
    }

    pub fn to_bytes(self) -> [u8; BLOCK_LEN] {
        let mut out = [0; BLOCK_LEN];
        for (bytes, word) in out.as_chunks_mut().0.iter_mut().zip(self.0) {
            *bytes = word.to_le_bytes();
        }
        out
    }

    fn xor(&mut self, other: &Self) {
        for (word, other) in self.0.iter_mut().zip(&other.0) {
            *word ^= other;
        }
    }
}

/// The addition of `BLAKE2b` with the product of the low halves.
#[inline]
fn add(a: u64, b: u64) -> u64 {
    let product = (a & 0xFFFF_FFFF).wrapping_mul(b & 0xFFFF_FFFF);
    a.wrapping_add(b).wrapping_add(product.wrapping_mul(2))
}

/// The mixing function of `BLAKE2b` with that addition and without message words.
#[inline]
fn mix(words: &mut [u64; 16], [a, b, c, d]: [usize; 4]) {
    words[a] = add(words[a], words[b]);
    words[d] = (words[d] ^ words[a]).rotate_right(32);
    words[c] = add(words[c], words[d]);
    words[b] = (words[b] ^ words[c]).rotate_right(24);
    words[a] = add(words[a], words[b]);
    words[d] = (words[d] ^ words[a]).rotate_right(16);
    words[c] = add(words[c], words[d]);
    words[b] = (words[b] ^ words[c]).rotate_right(63);
}

/// The permutation `P` on 16 words.
#[inline]
fn permute(mut words: [u64; 16]) -> [u64; 16] {
    for step in STEPS {
        mix(&mut words, step);
    }
    words
}

/// The compression function `G`: two blocks into one.
#[inline]
fn compress(x: &Block, y: &Block) -> Block {
    let mixed = Block(std::array::from_fn(|i| x.0[i] ^ y.0[i]));
    let mut out = mixed;
    for row in out.0.as_chunks_mut().0 {
        *row = permute(*row);
    }
    for column in 0..8 {
        let at: [usize; 16] = std::array::from_fn(|i| 16 * (i / 2) + 2 * column + i % 2);
        for (at, word) in at.into_iter().zip(permute(at.map(|at| out.0[at]))) {
            out.0[at] = word;
        }
    }
    out.xor(&mixed);
    out
}

/// The place that is being filled.
#[derive(Clone, Copy)]
struct Place {
    pass: u32,
    slice: usize,
    lane: usize,
}

/// The pseudo-random words of a segment that do not depend on the password.
struct Addresses {
    input: Block,
    words: Block,
}

impl Addresses {
    fn new(place: Place, blocks: usize, passes: u32) -> Self {
        let mut input = Block::ZERO;
        input.0[..6].copy_from_slice(&[
            u64::from(place.pass),
            place.lane as u64,
            place.slice as u64,
            blocks as u64,
            u64::from(passes),
            u64::from(TYPE),
        ]);
        let mut out = Self { input, words: Block::ZERO };
        out.next();
        out
    }

    fn next(&mut self) {
        self.input.0[6] += 1;
        self.words = compress(&Block::ZERO, &compress(&Block::ZERO, &self.input));
    }

    /// The word for the block `index` of the segment. The indices come in order.
    fn word(&mut self, index: usize) -> u64 {
        if index > 0 && index.is_multiple_of(WORDS) {
            self.next();
        }
        self.words.0[index % WORDS]
    }
}

/// The blocks, lane after lane.
pub struct Memory {
    blocks: Vec<Block>,
    lanes: usize,
    /// The blocks of a lane, and those that a slice has of it.
    lane_len: usize,
    segment: usize,
    passes: u32,
}

impl Memory {
    pub fn new(params: Params) -> Result<Self, Error> {
        let lanes = params.parallelism as usize;
        let segment = params.memory_kib as usize / (SLICES * lanes);
        let lane_len = SLICES * segment;
        let mut blocks = Vec::new();
        blocks.try_reserve_exact(lanes * lane_len).map_err(|_| Error::OutOfMemory)?;
        blocks.resize(lanes * lane_len, Block::ZERO);
        Ok(Self { blocks, lanes, lane_len, segment, passes: params.iterations })
    }

    /// One of the first two blocks of a lane.
    pub fn start(&mut self, lane: u32, column: u32) -> &mut Block {
        &mut self.blocks[lane as usize * self.lane_len + column as usize]
    }

    /// Fills the memory and gives the sum of the last block of each lane.
    pub fn fill(mut self) -> Block {
        for pass in 0..self.passes {
            for slice in 0..SLICES {
                for lane in 0..self.lanes {
                    self.fill_segment(Place { pass, slice, lane });
                }
            }
        }
        let mut out = Block::ZERO;
        for lane in self.blocks.chunks(self.lane_len) {
            out.xor(&lane[self.lane_len - 1]);
        }
        out
    }

    fn fill_segment(&mut self, place: Place) {
        let first_half = place.pass == 0 && place.slice < SLICES / 2;
        let mut addresses = first_half.then(|| Addresses::new(place, self.blocks.len(), self.passes));
        let start = if place.pass == 0 && place.slice == 0 { 2 } else { 0 };
        let lane = place.lane * self.lane_len;
        for index in start..self.segment {
            let column = place.slice * self.segment + index;
            let previous = &self.blocks[lane + (column + self.lane_len - 1) % self.lane_len];
            let word = addresses.as_mut().map_or(previous.0[0], |addresses| addresses.word(index));
            let mut block = compress(previous, &self.blocks[self.reference(place, index, word)]);
            if place.pass > 0 {
                block.xor(&self.blocks[lane + column]);
            }
            self.blocks[lane + column] = block;
        }
    }

    /// The block that `word` chooses among those that the block `index` of a segment may read (section 3.4.2).
    fn reference(&self, place: Place, index: usize, word: u64) -> usize {
        let first_slice = place.pass == 0 && place.slice == 0;
        let lane = if first_slice { place.lane } else { (word >> 32) as usize % self.lanes };
        let finished = if place.pass == 0 { place.slice } else { SLICES - 1 } * self.segment;
        let area = match (lane == place.lane, index) {
            (true, _) => finished + index - 1,
            // The block before the first of a segment is the last of the slice before, which another lane may be
            // reading.
            (false, 0) => finished - 1,
            (false, _) => finished,
        };
        let low = word & 0xFFFF_FFFF;
        let back = ((area as u64 * ((low * low) >> 32)) >> 32) as usize;
        let start = if place.pass == 0 { 0 } else { (place.slice + 1) * self.segment };
        lane * self.lane_len + (start + area - 1 - back) % self.lane_len
    }
}

/// The memory depends on the password, so it does not go back to the system as it is.
impl Drop for Memory {
    fn drop(&mut self) {
        self.blocks.fill(Block::ZERO);
        std::hint::black_box(&self.blocks);
    }
}
