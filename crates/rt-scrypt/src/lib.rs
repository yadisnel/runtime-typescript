//! scrypt (RFC 7914), to check the passwords that other systems stored. New ones use Argon2id.
#![forbid(unsafe_code)]

mod block_mix;
mod romix;

use std::hint::black_box;

use rt_crypto::Sha256;
use rt_crypto::pbkdf2::pbkdf2;

/// The words of 32 bits of a block whose `r` is 1: two blocks of Salsa20.
const WORDS: usize = 32;

/// How much a hash costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    /// The logarithm in base 2 of the cost in memory and time, `N`.
    pub log_n: u8,
    /// The size of the block, `r`.
    pub r: u32,
    /// How many times it runs, one after another, `p`.
    pub p: u32,
}

impl Params {
    /// The memory that a hash takes, in KiB; none for parameters that RFC 7914 does not take or that do not fit.
    #[must_use]
    pub fn memory_kib(self) -> Option<u64> {
        let (r, p) = (u64::from(self.r), u64::from(self.p));
        // N is less than 2^(128 * r / 8), and r * p less than 2^30.
        let is_taken = r > 0 && p > 0 && r * p < 1 << 30 && self.log_n > 0 && u64::from(self.log_n) < 16 * r;
        if !is_taken || self.log_n >= 48 {
            return None;
        }
        // The table, the block, the other block that it writes on and the `p` blocks.
        (r * 128).checked_mul((1 << self.log_n) + 2 + p).map(|bytes| bytes.div_ceil(1024))
    }
}

/// Fills `out` with the scrypt key of `password` and `salt`. It is slow and takes [`Params::memory_kib`]. False, with
/// nothing done, for parameters that it does not take and for an empty `out` or one over 2^32 - 1 blocks of 32 bytes.
#[must_use]
pub fn scrypt(password: &[u8], salt: &[u8], params: Params, out: &mut [u8]) -> bool {
    let has_length = !out.is_empty() && u32::try_from(out.len().div_ceil(32)).is_ok();
    let sizes = params.memory_kib().and_then(|_| {
        let words = usize::try_from(params.r).ok()?.checked_mul(WORDS)?;
        Some((words, words.checked_mul(1 << params.log_n)?, usize::try_from(params.p).ok()?.checked_mul(words * 4)?))
    });
    let Some((words, table, length)) = sizes.filter(|_| has_length) else { return false };
    let mut bytes = vec![0; length];
    pbkdf2::<Sha256>(password, salt, 1, &mut bytes);
    let mut table = vec![0; table];
    let mut block = vec![0; words];
    let mut spare = vec![0; words];
    for chunk in bytes.chunks_exact_mut(words * 4) {
        for (word, from) in block.iter_mut().zip(chunk.as_chunks().0) {
            *word = u32::from_le_bytes(*from);
        }
        romix::romix(&mut block, &mut table, &mut spare);
        for (to, word) in chunk.as_chunks_mut().0.iter_mut().zip(&block) {
            *to = word.to_le_bytes();
        }
    }
    pbkdf2::<Sha256>(password, &bytes, 1, out);
    bytes.fill(0);
    for words in [&mut table, &mut block, &mut spare] {
        words.fill(0);
    }
    // The compiler takes the zeros as read, so it cannot leave them out.
    black_box((&bytes, &table, &block, &spare));
    true
}
