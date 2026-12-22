//! The compression function without processor instructions, from `src/portable.rs` of `blake3`.

use crate::arch::Compress;
use crate::{BLOCK_LEN, Batch, Block, CvWords, IV, MSG_SCHEDULE, OUT_LEN, counter_words, cv_bytes};

#[inline(always)]
fn g(state: &mut [u32; 16], [a, b, c, d]: [usize; 4], x: u32, y: u32) {
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(x);
    state[d] = (state[d] ^ state[a]).rotate_right(16);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(12);
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(y);
    state[d] = (state[d] ^ state[a]).rotate_right(8);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(7);
}

#[inline(always)]
fn round(state: &mut [u32; 16], msg: &[u32; 16], order: &[usize; 16]) {
    // The columns.
    g(state, [0, 4, 8, 12], msg[order[0]], msg[order[1]]);
    g(state, [1, 5, 9, 13], msg[order[2]], msg[order[3]]);
    g(state, [2, 6, 10, 14], msg[order[4]], msg[order[5]]);
    g(state, [3, 7, 11, 15], msg[order[6]], msg[order[7]]);
    // The diagonals.
    g(state, [0, 5, 10, 15], msg[order[8]], msg[order[9]]);
    g(state, [1, 6, 11, 12], msg[order[10]], msg[order[11]]);
    g(state, [2, 7, 8, 13], msg[order[12]], msg[order[13]]);
    g(state, [3, 4, 9, 14], msg[order[14]], msg[order[15]]);
}

/// The 16 words of output; the first eight are the chaining value.
pub fn compress(cv: &CvWords, block: Block<'_>) -> [u32; 16] {
    let mut msg = [0; 16];
    for (word, bytes) in msg.iter_mut().zip(block.bytes.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    let [low, high] = counter_words(block.counter);
    let mut state = [0; 16];
    state[..8].copy_from_slice(cv);
    state[8..12].copy_from_slice(&IV[..4]);
    state[12..].copy_from_slice(&[low, high, u32::from(block.len), u32::from(block.flags)]);
    for order in &MSG_SCHEDULE {
        round(&mut state, &msg, order);
    }
    for i in 0..8 {
        state[i] ^= state[i + 8];
        state[i + 8] ^= cv[i];
    }
    state
}

/// Writes the chaining value of each input, one after another, with `compress` for each block.
pub fn hash_many<const N: usize>(inputs: &[[u8; N]], batch: Batch<'_>, compress: Compress, out: &mut [u8]) {
    debug_assert_eq!(N % BLOCK_LEN, 0, "whole blocks");
    debug_assert!(out.len() >= inputs.len() * OUT_LEN, "room for every value");
    for (i, (input, out)) in inputs.iter().zip(out.as_chunks_mut::<OUT_LEN>().0).enumerate() {
        let mut cv = *batch.key;
        let counter = batch.skip(i).counter;
        for (at, bytes) in input.as_chunks::<BLOCK_LEN>().0.iter().enumerate() {
            let flags = batch.block_flags(at, N / BLOCK_LEN);
            let words = compress(&cv, Block { bytes, len: BLOCK_LEN as u8, counter, flags });
            cv.copy_from_slice(&words[..8]);
        }
        *out = cv_bytes(&cv);
    }
}
