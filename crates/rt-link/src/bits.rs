//! Fields of bits of a relocated value.

use std::ops::Range;

pub(crate) trait BitExtraction {
    /// Extract range bits from the provided `value`.
    #[must_use]
    fn extract_bit_range(self, range: Range<u32>) -> u64;
}

impl BitExtraction for u64 {
    fn extract_bit_range(self, range: Range<u32>) -> u64 {
        if range.start == 0 && range.end == u64::BITS {
            return self;
        }
        debug_assert!(range.start < range.end);
        debug_assert!(range.end <= u64::BITS);
        (self >> range.start) & ((1 << range.len()) - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_operations() {
        assert_eq!(0b11000, 0b1100_0000u64.extract_bit_range(3..8));
        assert_eq!(
            0b1010_1010_0000,
            0b10101010_00001111u64.extract_bit_range(4..16)
        );
        assert_eq!(u32::MAX, u64::MAX.extract_bit_range(0..32) as u32);
        assert_eq!(u64::MAX, u64::MAX.extract_bit_range(0..64));
    }

    #[test]
    #[should_panic = "assertion failed: range.start < range.end"]
    fn test_extract_bits_wrong_range() {
        let _ = 0u64.extract_bit_range(2..2);
    }

    #[test]
    #[should_panic = "assertion failed: range.end <= u64::BITS"]
    fn test_extract_bits_too_large() {
        let _ = 0u64.extract_bit_range(0..100);
    }
}
