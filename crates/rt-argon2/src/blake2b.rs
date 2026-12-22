//! `BLAKE2b` without a key (RFC 7693).

const BLOCK_LEN: usize = 128;

const IV: [u64; 8] = [
    0x6A09_E667_F3BC_C908,
    0xBB67_AE85_84CA_A73B,
    0x3C6E_F372_FE94_F82B,
    0xA54F_F53A_5F1D_36F1,
    0x510E_527F_ADE6_82D1,
    0x9B05_688C_2B3E_6C1F,
    0x1F83_D9AB_FB41_BD6B,
    0x5BE0_CD19_137E_2179,
];

/// The order of the message words in each round. Rounds 10 and 11 repeat the first two.
const SIGMA: [[usize; 16]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
];

/// The words that each step of a round mixes: the columns and then the diagonals.
pub const STEPS: [[usize; 4]; 8] = [
    [0, 4, 8, 12],
    [1, 5, 9, 13],
    [2, 6, 10, 14],
    [3, 7, 11, 15],
    [0, 5, 10, 15],
    [1, 6, 11, 12],
    [2, 7, 8, 13],
    [3, 4, 9, 14],
];

/// A `BLAKE2b` hash in progress.
#[derive(Clone)]
pub struct Blake2b {
    state: [u64; 8],
    block: [u8; BLOCK_LEN],
    block_len: usize,
    /// The bytes compressed. The hash counts them in 128 bits, and the upper half is always zero here.
    count: u64,
}

impl Blake2b {
    /// A hash of `len` bytes. `BLAKE2b` gives from 1 to 64, and other lengths are taken as the nearest of them.
    pub fn new(len: usize) -> Self {
        let mut state = IV;
        // The parameters: no key, one leaf, one level and the length.
        state[0] ^= 0x0101_0000 ^ len.clamp(1, 64) as u64;
        Self { state, block: [0; BLOCK_LEN], block_len: 0, count: 0 }
    }

    /// Adds input.
    pub fn update(&mut self, mut input: &[u8]) {
        while !input.is_empty() {
            // A full block waits for more input, because the last one is marked.
            if self.block_len == BLOCK_LEN {
                self.compress(false);
                self.block_len = 0;
            }
            let (now, rest) = input.split_at(input.len().min(BLOCK_LEN - self.block_len));
            self.block[self.block_len..][..now.len()].copy_from_slice(now);
            self.block_len += now.len();
            input = rest;
        }
    }

    /// The hash. Its first bytes, as many as [`Blake2b::new`] was given, are the result.
    pub fn finish(mut self) -> [u8; 64] {
        self.block[self.block_len..].fill(0);
        self.compress(true);
        let mut out = [0; 64];
        for (bytes, word) in out.as_chunks_mut().0.iter_mut().zip(self.state) {
            *bytes = word.to_le_bytes();
        }
        out
    }

    fn compress(&mut self, last: bool) {
        self.count += self.block_len as u64;
        let mut message = [0; 16];
        for (word, bytes) in message.iter_mut().zip(self.block.as_chunks().0) {
            *word = u64::from_le_bytes(*bytes);
        }
        let mut v = [0; 16];
        v[..8].copy_from_slice(&self.state);
        v[8..].copy_from_slice(&IV);
        v[12] ^= self.count;
        v[14] ^= if last { u64::MAX } else { 0 };
        for order in SIGMA.iter().cycle().take(12) {
            for (step, words) in STEPS.iter().zip(order.as_chunks::<2>().0) {
                mix(&mut v, *step, message[words[0]], message[words[1]]);
            }
        }
        for (i, word) in self.state.iter_mut().enumerate() {
            *word ^= v[i] ^ v[i + 8];
        }
    }
}

fn mix(words: &mut [u64; 16], [a, b, c, d]: [usize; 4], first: u64, second: u64) {
    words[a] = words[a].wrapping_add(words[b]).wrapping_add(first);
    words[d] = (words[d] ^ words[a]).rotate_right(32);
    words[c] = words[c].wrapping_add(words[d]);
    words[b] = (words[b] ^ words[c]).rotate_right(24);
    words[a] = words[a].wrapping_add(words[b]).wrapping_add(second);
    words[d] = (words[d] ^ words[a]).rotate_right(16);
    words[c] = words[c].wrapping_add(words[d]);
    words[b] = (words[b] ^ words[c]).rotate_right(63);
}
