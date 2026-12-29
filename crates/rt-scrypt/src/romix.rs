//! `scryptROMix` (RFC 7914, section 5).

use crate::block_mix::block_mix;

/// Mixes `block` through `table`, of a power of 2 of blocks. `spare` is a block that it writes on.
pub(crate) fn romix(block: &mut [u32], table: &mut [u32], spare: &mut [u32]) {
    let words = block.len();
    let rounds = table.len() / words;
    for entry in table.chunks_exact_mut(words) {
        entry.copy_from_slice(block);
        block_mix(entry, block);
    }
    for _ in 0..rounds {
        // The first word of the last 64 bytes, modulo the rounds.
        let at = block[words - 16] as usize & (rounds - 1);
        for ((to, one), other) in spare.iter_mut().zip(&*block).zip(&table[at * words..][..words]) {
            *to = one ^ other;
        }
        block_mix(spare, block);
    }
}
