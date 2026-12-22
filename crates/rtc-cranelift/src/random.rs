//! A generator of numbers for the property tests, in place of `proptest` and `mutatis`. Its sequence is always the same,
//! so a failure repeats.

/// SplitMix64.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A number below `bound`.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.bits() % bound as u64).expect("below a `usize`")
    }

    /// Bits of which a random count of the high ones repeat the sign, so that short numbers appear as often as long ones.
    pub(crate) fn number(&mut self) -> u64 {
        let shift = self.below(64);
        (self.bits().cast_signed() >> shift).cast_unsigned()
    }
}
