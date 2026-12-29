//! The part of Blowfish that bcrypt uses: its key schedule, with a salt, and its encryption of a block.

use std::hint::black_box;

use crate::tables;

/// A key expanded. It is erased when it is dropped.
pub(crate) struct Blowfish {
    subkeys: [u32; 18],
    boxes: [[u32; 256]; 4],
}

/// The words of some bytes, the highest byte first, from the start again when they end.
struct Words<'a> {
    bytes: std::iter::Cycle<std::slice::Iter<'a, u8>>,
}

impl<'a> Words<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes: bytes.iter().cycle() }
    }

    fn next(&mut self) -> u32 {
        self.bytes.by_ref().take(4).fold(0, |word, byte| (word << 8) | u32::from(*byte))
    }
}

impl Blowfish {
    /// The state before any key.
    pub(crate) fn new() -> Self {
        Self { subkeys: tables::P, boxes: tables::S }
    }

    fn round(&self, half: u32) -> u32 {
        let [a, b, c, d] = half.to_be_bytes().map(usize::from);
        (self.boxes[0][a].wrapping_add(self.boxes[1][b]) ^ self.boxes[2][c]).wrapping_add(self.boxes[3][d])
    }

    /// The two halves of a block encrypted.
    pub(crate) fn encrypt(&self, [mut left, mut right]: [u32; 2]) -> [u32; 2] {
        for pair in self.subkeys[..16].as_chunks::<2>().0 {
            left ^= pair[0];
            right ^= self.round(left);
            right ^= pair[1];
            left ^= self.round(right);
        }
        [right ^ self.subkeys[17], left ^ self.subkeys[16]]
    }

    /// Mixes `key` into the state.
    pub(crate) fn expand(&mut self, key: &[u8]) {
        self.salted_expand(&[0], key);
    }

    /// Mixes `key` into the state, with the words of `salt` in each block.
    pub(crate) fn salted_expand(&mut self, salt: &[u8], key: &[u8]) {
        let mut key = Words::new(key);
        for subkey in &mut self.subkeys {
            *subkey ^= key.next();
        }
        let mut salt = Words::new(salt);
        let mut block = [0; 2];
        for at in 0..self.subkeys.len() / 2 {
            block = self.encrypt(block.map(|half| half ^ salt.next()));
            self.subkeys[2 * at..][..2].copy_from_slice(&block);
        }
        for table in 0..self.boxes.len() {
            for at in 0..self.boxes[table].len() / 2 {
                block = self.encrypt(block.map(|half| half ^ salt.next()));
                self.boxes[table][2 * at..][..2].copy_from_slice(&block);
            }
        }
    }
}

impl Drop for Blowfish {
    fn drop(&mut self) {
        self.subkeys.fill(0);
        self.boxes.fill([0; 256]);
        // The compiler takes the zeros as read, so it cannot leave them out.
        black_box((&self.subkeys, &self.boxes));
    }
}
