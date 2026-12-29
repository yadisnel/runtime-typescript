//! bcrypt (Provos and Mazières, 1999), to check the passwords that other systems stored. New ones use Argon2id.
#![forbid(unsafe_code)]

mod blowfish;
mod tables;

use blowfish::Blowfish;

/// The costs it takes: the logarithm in base 2 of the rounds.
pub const COSTS: std::ops::RangeInclusive<u32> = 4..=31;
/// The bytes of a password that count, with the zero at its end.
pub const LONGEST_PASSWORD: usize = 72;

/// `OrpheanBeholderScryDoubt`, which is encrypted 64 times.
const TEXT: [[u32; 2]; 3] = [[0x4f72_7068, 0x6561_6e42], [0x6568_6f6c, 0x6465_7253], [0x6372_7944, 0x6f75_6274]];

/// The bcrypt hash of `password` and the zero that ends it, cut at 72 bytes as every implementation does. It is slow:
/// each cost takes twice the time of the one before. None for a cost out of [`COSTS`].
#[must_use]
pub fn bcrypt(cost: u32, salt: &[u8; 16], password: &[u8]) -> Option<[u8; 23]> {
    if !COSTS.contains(&cost) {
        return None;
    }
    let mut key = [0; LONGEST_PASSWORD];
    let length = password.len().min(LONGEST_PASSWORD);
    key[..length].copy_from_slice(&password[..length]);
    let used = &key[..(length + 1).min(LONGEST_PASSWORD)];
    let mut state = Blowfish::new();
    state.salted_expand(salt, used);
    for _ in 0..1_u32 << cost {
        state.expand(used);
        state.expand(salt);
    }
    key.fill(0);
    std::hint::black_box(&key);
    let mut hash = [0; 24];
    for (block, out) in TEXT.into_iter().zip(hash.as_chunks_mut::<8>().0) {
        let [left, right] = (0..64).fold(block, |block, _| state.encrypt(block));
        out[..4].copy_from_slice(&left.to_be_bytes());
        out[4..].copy_from_slice(&right.to_be_bytes());
    }
    // The hash that is stored leaves out the last byte.
    hash.first_chunk().copied()
}
