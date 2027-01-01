//! What the codes of a block mean, in the form in which its tables keep it.

/// A code with its meaning: a literal, the end of the block, or the base of a length or of a distance with how many bits
/// of the stream are added to it. Everything is in one number, so that a step of the reader takes one load:
///
/// - bits 0 to 7: the length of the code, 0 in a place of a table without one;
/// - bits 8 to 11: how many extra bits follow the code;
/// - bits 13 to 15: [`Entry::LITERAL`], [`Entry::END`] and [`Entry::WRONG`];
/// - bits 16 to 31: the value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Entry(u32);

impl Entry {
    const LITERAL: u32 = 1 << 13;
    const END: u32 = 1 << 14;
    const NOT_ONE: u32 = 1 << 15;
    pub(crate) const NONE: Self = Self(0);
    /// A code that no stream may use, though the fixed tables have some.
    pub(crate) const WRONG: Self = Self(Self::NOT_ONE);

    /// A value with `extra` bits behind its code.
    pub(crate) const fn value_of(base: u16, extra: u8) -> Self {
        Self((base as u32) << 16 | (extra as u32) << 8)
    }

    /// The same meaning with a code of `length` bits.
    pub(crate) const fn coded(self, length: u32) -> Self {
        Self(self.0 | length)
    }

    #[inline]
    pub(crate) fn length(self) -> u32 {
        self.0 & 0xff
    }

    #[inline]
    pub(crate) fn extra(self) -> u32 {
        self.0 >> 8 & 0xf
    }

    #[inline]
    pub(crate) fn value(self) -> usize {
        (self.0 >> 16) as usize
    }

    /// The byte of a literal.
    #[inline]
    pub(crate) fn literal(self) -> Option<u8> {
        let [.., byte, _] = self.0.to_le_bytes();
        (self.0 & Self::LITERAL != 0).then_some(byte)
    }

    #[inline]
    pub(crate) fn is_end(self) -> bool {
        self.0 & Self::END != 0
    }

    #[inline]
    pub(crate) fn is_wrong(self) -> bool {
        self.0 & Self::NOT_ONE != 0
    }

    /// Whether it is the base of a length or of a distance.
    #[inline]
    pub(crate) fn is_base(self) -> bool {
        self.0 & (Self::LITERAL | Self::END | Self::NOT_ONE) == 0
    }
}

pub(crate) const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
pub(crate) const LEN_EXTRA: [u8; 29] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
pub(crate) const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
pub(crate) const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// The symbols of the lengths of the other codes, as they are.
pub(crate) const PLAIN: [Entry; 19] = {
    let mut all = [Entry::NONE; 19];
    let mut symbol = 0_u16;
    while symbol < 19 {
        all[symbol as usize] = Entry::value_of(symbol, 0);
        symbol += 1;
    }
    all
};

/// The literals, the end of the block and the lengths.
pub(crate) const LITERALS: [Entry; 288] = {
    let mut all = [Entry::WRONG; 288];
    let mut symbol = 0;
    while symbol < 256 {
        all[symbol as usize] = Entry(symbol << 16 | Entry::LITERAL);
        symbol += 1;
    }
    all[256] = Entry(Entry::END);
    let mut code = 0;
    while code < LEN_BASE.len() {
        all[257 + code] = Entry::value_of(LEN_BASE[code], LEN_EXTRA[code]);
        code += 1;
    }
    all
};

pub(crate) const DISTANCES: [Entry; 32] = {
    let mut all = [Entry::WRONG; 32];
    let mut code = 0;
    while code < DIST_BASE.len() {
        all[code] = Entry::value_of(DIST_BASE[code], DIST_EXTRA[code]);
        code += 1;
    }
    all
};

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn a_number_keeps_all_that_a_code_means() {
        let kinds =
            |entry: Entry| (entry.literal(), entry.is_end(), entry.is_wrong(), entry.is_base());
        for (byte, entry) in (0..=u8::MAX).zip(LITERALS) {
            assert_eq!(kinds(entry.coded(15)), (Some(byte), false, false, false));
            assert_eq!(entry.coded(15).length(), 15);
        }
        assert_eq!(kinds(LITERALS[256]), (None, true, false, false));
        assert_eq!(kinds(LITERALS[286]), (None, false, true, false));
        assert_eq!(kinds(DISTANCES[30]), (None, false, true, false));
        let far = DISTANCES[29].coded(7);
        assert_eq!(kinds(far), (None, false, false, true));
        assert_eq!((far.length(), far.extra(), far.value()), (7, 13, 24577));
        let long = LITERALS[284].coded(9);
        assert_eq!((long.length(), long.extra(), long.value()), (9, 5, 227));
    }
}
