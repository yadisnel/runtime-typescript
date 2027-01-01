//! The bits of a stream, the first one of each byte being the lowest.

/// Bit reader over a `feed`'s input plus the bits left over from the previous one.
#[derive(Clone, Copy)]
pub(crate) struct Bits<'a> {
    pub(crate) input: &'a [u8],
    pub(crate) pos: usize,
    pub(crate) buf: u64,
    /// The bits of `buf` that count, 63 at most.
    pub(crate) cnt: u32,
}

impl Bits<'_> {
    /// Ensures `n` bits (≤ 56) if the input allows it.
    #[inline]
    pub(crate) fn need(&mut self, n: u32) -> bool {
        while self.cnt < n {
            let Some(&b) = self.input.get(self.pos) else {
                return false;
            };
            self.buf |= u64::from(b) << self.cnt;
            self.cnt += 8;
            self.pos += 1;
        }
        true
    }

    /// Loads 56 bits, or the ones that the input has.
    #[inline]
    pub(crate) fn fill(&mut self) {
        if self.refill() {
            self.trim();
        } else {
            self.need(56);
        }
    }

    /// Loads at least 56 bits with one read of 8 bytes, or says that the input has fewer. What does not fit stays over
    /// `cnt` as it is in the input, where the next read writes the same: [`Bits::trim`] takes it out.
    #[inline]
    pub(crate) fn refill(&mut self) -> bool {
        let Some(next) = self.input.get(self.pos..).and_then(<[u8]>::first_chunk) else {
            return false;
        };
        self.buf |= u64::from_le_bytes(*next) << self.cnt;
        self.pos += ((63 - self.cnt) / 8) as usize;
        // The bytes that fit: 56 bits and the ones that `cnt` had over a whole number of them.
        self.cnt |= 0x38;
        true
    }

    /// Leaves only the bits that count.
    #[inline]
    pub(crate) fn trim(&mut self) {
        self.buf &= (1 << self.cnt) - 1;
    }

    #[inline]
    pub(crate) fn take(&mut self, n: u32) -> u32 {
        let [b0, b1, b2, b3, ..] = (self.buf & ((1u64 << n) - 1)).to_le_bytes();
        let v = u32::from_le_bytes([b0, b1, b2, b3]);
        self.buf >>= n;
        self.cnt -= n;
        v
    }

    /// Passes over `n` bits that are there, 15 at most.
    #[inline]
    pub(crate) fn skip(&mut self, n: u32) {
        self.buf >>= n & 15;
        self.cnt -= n;
    }

    pub(crate) fn mark(&self) -> (usize, u64, u32) {
        (self.pos, self.buf, self.cnt)
    }

    pub(crate) fn reset(&mut self, m: (usize, u64, u32)) {
        (self.pos, self.buf, self.cnt) = m;
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn eight_bytes_at_once_are_the_same_as_one_by_one() {
        let input: Vec<u8> =
            (0_u32..40).map(|at| at.wrapping_mul(0x9e37_79b9).to_le_bytes()[3]).collect();
        for taken in 1..=48 {
            let start = Bits { input: &input, pos: 0, buf: 0, cnt: 0 };
            let (mut fast, mut slow) = (start, start);
            for _ in 0..20 {
                fast.fill();
                slow.need(56);
                assert!(fast.cnt < 64);
                if slow.cnt < taken {
                    assert_eq!(fast.mark(), slow.mark(), "the input ends the same");
                    break;
                }
                assert_eq!(fast.take(taken), slow.take(taken));
                assert_eq!(8 * fast.pos - fast.cnt as usize, 8 * slow.pos - slow.cnt as usize);
            }
        }
    }
}
