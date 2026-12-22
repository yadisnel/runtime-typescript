//! The tree of BLAKE3, from `src/lib.rs` of `blake3`: chunks of 1 KiB are its leaves, and a parent node hashes the
//! chaining values of its two children. The longest whole subtrees of each piece of input are hashed with as many lanes
//! as the processor has.

use crate::arch::{MAX_DEGREE, Platform};
use crate::{BLOCK_LEN, Batch, Block, CHUNK_LEN, CvBytes, CvWords, IV, KEY_LEN, OUT_LEN, cv_bytes, cv_words};

const CHUNK_START: u8 = 1 << 0;
const CHUNK_END: u8 = 1 << 1;
const PARENT: u8 = 1 << 2;
const ROOT: u8 = 1 << 3;
const KEYED_HASH: u8 = 1 << 4;
const DERIVE_KEY_CONTEXT: u8 = 1 << 5;
const DERIVE_KEY_MATERIAL: u8 = 1 << 6;

/// The levels of the tree of the longest input, of 2^64 bytes.
const MAX_DEPTH: usize = 54;

/// What every node of a tree has in common.
#[derive(Clone, Copy)]
struct Mode {
    key: CvWords,
    flags: u8,
    platform: Platform,
}

/// A node before its last compression, which gives a chaining value or, at the root, output of any length.
struct Output {
    cv: CvWords,
    block: [u8; BLOCK_LEN],
    len: u8,
    counter: u64,
    flags: u8,
    platform: Platform,
}

impl Output {
    fn compress(&self, counter: u64, flags: u8) -> [u32; 16] {
        let block = Block { bytes: &self.block, len: self.len, counter, flags: self.flags | flags };
        self.platform.compress()(&self.cv, block)
    }

    fn chaining_value(&self) -> CvBytes {
        let mut cv = [0; 8];
        cv.copy_from_slice(&self.compress(self.counter, 0)[..8]);
        cv_bytes(&cv)
    }

    /// Fills `out` as the root. The counter of the root numbers the blocks of output.
    fn root(&self, out: &mut [u8]) {
        for (counter, block) in out.chunks_mut(2 * OUT_LEN).enumerate() {
            let words = self.compress(counter as u64, ROOT);
            for (bytes, word) in block.chunks_mut(4).zip(words) {
                bytes.copy_from_slice(&word.to_le_bytes()[..bytes.len()]);
            }
        }
    }
}

/// The parent node of two chaining values, one after the other in `block`.
fn parent(block: [u8; BLOCK_LEN], mode: &Mode) -> Output {
    let Mode { key, flags, platform } = *mode;
    Output { cv: key, block, len: BLOCK_LEN as u8, counter: 0, flags: flags | PARENT, platform }
}

/// The parent node of `left` and `right`.
fn parent_of(left: &CvBytes, right: &CvBytes, mode: &Mode) -> Output {
    let mut block = [0; BLOCK_LEN];
    block[..OUT_LEN].copy_from_slice(left);
    block[OUT_LEN..].copy_from_slice(right);
    parent(block, mode)
}

/// A chunk that is not whole, or that may be the root.
#[derive(Clone)]
struct Chunk {
    cv: CvWords,
    counter: u64,
    block: [u8; BLOCK_LEN],
    block_len: usize,
    blocks: usize,
}

impl Chunk {
    fn new(mode: &Mode, counter: u64) -> Self {
        Self { cv: mode.key, counter, block: [0; BLOCK_LEN], block_len: 0, blocks: 0 }
    }

    fn len(&self) -> usize {
        BLOCK_LEN * self.blocks + self.block_len
    }

    fn start_flag(&self) -> u8 {
        if self.blocks == 0 { CHUNK_START } else { 0 }
    }

    fn compress(&mut self, bytes: &[u8; BLOCK_LEN], mode: &Mode) {
        let flags = mode.flags | self.start_flag();
        let block = Block { bytes, len: BLOCK_LEN as u8, counter: self.counter, flags };
        let words = mode.platform.compress()(&self.cv, block);
        self.cv.copy_from_slice(&words[..8]);
        self.blocks += 1;
    }

    /// Moves the start of `input` to the free part of the block.
    fn fill<'a>(&mut self, input: &'a [u8]) -> &'a [u8] {
        let (now, rest) = input.split_at(input.len().min(BLOCK_LEN - self.block_len));
        self.block[self.block_len..][..now.len()].copy_from_slice(now);
        self.block_len += now.len();
        rest
    }

    /// Adds `input`, which fits in the chunk. The last block stays, because it takes the flag of the end.
    fn update(&mut self, mut input: &[u8], mode: &Mode) {
        debug_assert!(self.len() + input.len() <= CHUNK_LEN, "one chunk");
        if self.block_len > 0 {
            input = self.fill(input);
            if input.is_empty() {
                return;
            }
            let block = std::mem::replace(&mut self.block, [0; BLOCK_LEN]);
            self.compress(&block, mode);
            self.block_len = 0;
        }
        while let Some((block, rest)) = input.split_first_chunk().filter(|(_, rest)| !rest.is_empty()) {
            self.compress(block, mode);
            input = rest;
        }
        self.fill(input);
    }

    fn output(&self, mode: &Mode) -> Output {
        Output {
            cv: self.cv,
            block: self.block,
            len: self.block_len as u8,
            counter: self.counter,
            flags: mode.flags | self.start_flag() | CHUNK_END,
            platform: mode.platform,
        }
    }
}

/// Hashes up to [`MAX_DEGREE`] chunks, none of them the root, and returns how many chaining values it wrote.
fn hash_chunks(input: &[u8], counter: u64, mode: &Mode, out: &mut [u8]) -> usize {
    let (whole, rest) = input.as_chunks::<CHUNK_LEN>();
    let batch = Batch { key: &mode.key, counter, step: 1, flags: mode.flags, start: CHUNK_START, end: CHUNK_END };
    mode.platform.hash_many(whole, batch, out);
    if rest.is_empty() {
        return whole.len();
    }
    let mut chunk = Chunk::new(mode, counter + whole.len() as u64);
    chunk.update(rest, mode);
    out[whole.len() * OUT_LEN..][..OUT_LEN].copy_from_slice(&chunk.output(mode).chaining_value());
    whole.len() + 1
}

/// Hashes the parents of `children`, chaining values one after another, and returns how many values it wrote. A child
/// without a pair is copied.
fn hash_parents(children: &[u8], mode: &Mode, out: &mut [u8]) -> usize {
    let (parents, rest) = children.as_chunks::<BLOCK_LEN>();
    let batch = Batch { key: &mode.key, counter: 0, step: 0, flags: mode.flags | PARENT, start: 0, end: 0 };
    mode.platform.hash_many(parents, batch, out);
    out[parents.len() * OUT_LEN..][..rest.len()].copy_from_slice(rest);
    parents.len() + rest.len() / OUT_LEN
}

/// The length of the left subtree of an input of more than one chunk: the largest power of two chunks that leaves
/// something for the right one.
fn left_len(len: usize) -> usize {
    debug_assert!(len > CHUNK_LEN, "two subtrees");
    1 << (len - 1).ilog2()
}

/// Hashes a subtree up to the level with as many chaining values as lanes, and returns how many it wrote. An input of
/// more than one chunk gives at least two, because the last parent could be the root.
fn hash_wide(input: &[u8], counter: u64, mode: &Mode, out: &mut [u8]) -> usize {
    let degree = mode.platform.degree();
    if input.len() <= degree * CHUNK_LEN {
        return hash_chunks(input, counter, mode, out);
    }
    let (left, right) = input.split_at(left_len(input.len()));
    let mut children = [0; 2 * MAX_DEGREE * OUT_LEN];
    // Without lanes, a left subtree of one chunk gives one value.
    let left_count = if left.len() == CHUNK_LEN { 1 } else { degree.max(2) };
    let (left_out, right_out) = children.split_at_mut(left_count * OUT_LEN);
    let written = hash_wide(left, counter, mode, left_out);
    debug_assert_eq!(written, left_count, "a whole left subtree");
    let count = left_count + hash_wide(right, counter + (left.len() / CHUNK_LEN) as u64, mode, right_out);
    let children = &children[..count * OUT_LEN];
    if left_count == 1 {
        out[..children.len()].copy_from_slice(children);
        return count;
    }
    hash_parents(children, mode, out)
}

/// The two chaining values under the top parent of a subtree of more than one chunk.
fn hash_subtree(input: &[u8], counter: u64, mode: &Mode) -> [CvBytes; 2] {
    let mut values = [0; MAX_DEGREE * OUT_LEN];
    let mut count = hash_wide(input, counter, mode, &mut values);
    while count > 2 {
        let children = values;
        count = hash_parents(&children[..count * OUT_LEN], mode, &mut values);
    }
    let [left, right, ..] = values.as_chunks().0 else { unreachable!("an array of at least two values") };
    [*left, *right]
}

/// The regular hash of an input that is all here, without the state of a [`Hasher`].
pub fn hash_whole(input: &[u8], platform: Platform) -> [u8; OUT_LEN] {
    let mode = Mode { key: IV, flags: 0, platform };
    let root = if input.len() <= CHUNK_LEN {
        let mut chunk = Chunk::new(&mode, 0);
        chunk.update(input, &mode);
        chunk.output(&mode)
    } else {
        let [left, right] = hash_subtree(input, 0, &mode);
        parent_of(&left, &right, &mode)
    };
    let mut out = [0; OUT_LEN];
    root.root(&mut out);
    out
}

/// The chaining values of the whole subtrees so far, from the largest to the smallest.
#[derive(Clone)]
struct Stack {
    values: [CvBytes; MAX_DEPTH + 1],
    len: usize,
}

impl Stack {
    fn push(&mut self, value: CvBytes) {
        self.values[self.len] = value;
        self.len += 1;
    }

    fn pop(&mut self) -> Option<CvBytes> {
        self.len = self.len.checked_sub(1)?;
        Some(self.values[self.len])
    }

    /// Joins subtrees until there is one for each bit of the number of `chunks`. It waits for the next input, because
    /// the last parent of a finished input is the root.
    fn merge(&mut self, chunks: u64, mode: &Mode) {
        while self.len > chunks.count_ones() as usize {
            let (Some(right), Some(left)) = (self.pop(), self.pop()) else { return };
            self.push(parent_of(&left, &right, mode).chaining_value());
        }
    }
}

/// A BLAKE3 hash in progress.
#[derive(Clone)]
pub struct Hasher {
    mode: Mode,
    chunk: Chunk,
    stack: Stack,
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Without the state, which may be secret.
impl std::fmt::Debug for Hasher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hasher").field("platform", &self.mode.platform).finish_non_exhaustive()
    }
}

impl Hasher {
    fn with_mode(key: CvWords, flags: u8, platform: Platform) -> Self {
        let mode = Mode { key, flags, platform };
        Self { mode, chunk: Chunk::new(&mode, 0), stack: Stack { values: [[0; OUT_LEN]; MAX_DEPTH + 1], len: 0 } }
    }

    pub(crate) fn new_on(platform: Platform) -> Self {
        Self::with_mode(IV, 0, platform)
    }

    pub(crate) fn new_keyed_on(key: &[u8; KEY_LEN], platform: Platform) -> Self {
        Self::with_mode(cv_words(key), KEYED_HASH, platform)
    }

    pub(crate) fn new_derive_key_on(context: &str, platform: Platform) -> Self {
        let mut hasher = Self::with_mode(IV, DERIVE_KEY_CONTEXT, platform);
        hasher.update(context.as_bytes());
        let mut key = [0; KEY_LEN];
        hasher.finalize(&mut key);
        Self::with_mode(cv_words(&key), DERIVE_KEY_MATERIAL, platform)
    }

    /// The regular hash.
    #[must_use]
    pub fn new() -> Self {
        Self::new_on(Platform::detect())
    }

    /// The hash with a key.
    #[must_use]
    pub fn new_keyed(key: &[u8; KEY_LEN]) -> Self {
        Self::new_keyed_on(key, Platform::detect())
    }

    /// The derivation of a key from the material given to [`Hasher::update`]. The context is a constant of the
    /// application, unique for each use.
    #[must_use]
    pub fn new_derive_key(context: &str) -> Self {
        Self::new_derive_key_on(context, Platform::detect())
    }

    /// Adds input.
    pub fn update(&mut self, mut input: &[u8]) {
        if self.chunk.len() > 0 {
            let (now, rest) = input.split_at(input.len().min(CHUNK_LEN - self.chunk.len()));
            self.chunk.update(now, &self.mode);
            input = rest;
            if input.is_empty() {
                return;
            }
            let value = self.chunk.output(&self.mode).chaining_value();
            self.push(value, self.chunk.counter);
            self.chunk = Chunk::new(&self.mode, self.chunk.counter + 1);
        }
        while input.len() > CHUNK_LEN {
            let (now, rest) = input.split_at(self.subtree_len(input.len()));
            self.add_subtree(now);
            input = rest;
        }
        if !input.is_empty() {
            self.chunk.update(input, &self.mode);
            // More input came, so nothing on the stack is the root.
            self.stack.merge(self.chunk.counter, &self.mode);
        }
    }

    /// The longest whole subtree at the start of an input of `len` bytes: a power of two that divides what was hashed
    /// before.
    fn subtree_len(&self, len: usize) -> usize {
        let longest = 1 << len.ilog2();
        match self.chunk.counter.trailing_zeros() {
            64 => longest,
            zeros => longest.min(CHUNK_LEN.checked_shl(zeros).filter(|n| *n > 0).unwrap_or(longest)),
        }
    }

    /// Adds a whole subtree at the start of a chunk.
    fn add_subtree(&mut self, input: &[u8]) {
        let (start, chunks) = (self.chunk.counter, (input.len() / CHUNK_LEN) as u64);
        if chunks == 1 {
            let mut chunk = Chunk::new(&self.mode, start);
            chunk.update(input, &self.mode);
            self.push(chunk.output(&self.mode).chaining_value(), start);
        } else {
            let [left, right] = hash_subtree(input, start, &self.mode);
            self.push(left, start);
            self.push(right, start + chunks / 2);
        }
        self.chunk.counter += chunks;
    }

    /// Adds the value of the subtree that starts at the chunk `start`.
    fn push(&mut self, value: CvBytes, start: u64) {
        self.stack.merge(start, &self.mode);
        self.stack.push(value);
    }

    /// Fills `out` with the hash of the input so far. A longer output starts with the shorter ones.
    pub fn finalize(&self, out: &mut [u8]) {
        // With an empty chunk, the last two subtrees make the first parent: `update` leaves the chunk empty only after
        // pushing the two halves of one.
        let (mut last, left) = match &self.stack.values[..self.stack.len] {
            [left @ .., a, b] if self.chunk.len() == 0 => (parent_of(a, b, &self.mode), left),
            left => (self.chunk.output(&self.mode), left),
        };
        for value in left.iter().rev() {
            last = parent_of(value, &last.chaining_value(), &self.mode);
        }
        last.root(out);
    }
}
