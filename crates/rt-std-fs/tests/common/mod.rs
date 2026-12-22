//! What the tests share.

/// A small generator, the same on every run.
pub struct Noise(pub u64);

impl Noise {
    /// A number under `limit`.
    pub fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 20) % u64::try_from(limit).expect("a small number")).expect("a small number")
    }
}
