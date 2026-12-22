//! Searches in the text of a match, in place of `memchr`: units that begin a match, and literals. No search takes longer
//! than the length of its text.

/// The bytes that a word holds.
const LANES: usize = size_of::<u64>();
const LOW: u64 = u64::MAX / 0xFF;
const HIGH: u64 = LOW << 7;

/// The lanes of `word` that are zero, by their high bit. Only the lowest one is exact.
#[inline(always)]
const fn zeros(word: u64) -> u64 {
    word.wrapping_sub(LOW) & !word & HIGH
}

/// The first byte of `text` that is one of `bytes`.
#[inline]
pub fn find_byte<const N: usize>(bytes: [u8; N], text: &[u8]) -> Option<usize> {
    let lanes = bytes.map(|byte| LOW * u64::from(byte));
    let (words, rest) = text.as_chunks::<LANES>();
    for (at, word) in words.iter().enumerate() {
        let word = u64::from_le_bytes(*word);
        let hits = lanes.iter().fold(0, |hits, lane| hits | zeros(word ^ lane));
        if hits != 0 {
            return Some(at * LANES + hits.trailing_zeros() as usize / 8);
        }
    }
    let at = rest.iter().position(|byte| bytes.contains(byte))?;
    Some(words.len() * LANES + at)
}

/// A unit of a text.
pub trait Unit: Copy + Eq {
    /// The first place of the unit in a text.
    fn first(self, text: &[Self]) -> Option<usize>;
}

impl Unit for u8 {
    #[inline]
    fn first(self, text: &[Self]) -> Option<usize> {
        find_byte([self], text)
    }
}

impl Unit for u16 {
    #[inline]
    fn first(self, text: &[Self]) -> Option<usize> {
        text.iter().position(|unit| *unit == self)
    }
}

/// How many units may be compared in vain before a search changes to the one that never goes back.
const PATIENCE: usize = 64;

/// A literal to search, which is not empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Literal<T> {
    units: Box<[T]>,
    /// For each unit, the length of the longest beginning of the literal that ends there, without being all of it.
    borders: Box<[u32]>,
}

impl<T: Unit> Literal<T> {
    /// A literal.
    pub fn new(units: &[T]) -> Self {
        let mut borders = vec![0_u32; units.len()];
        let mut length = 0;
        for at in 1..units.len() {
            while length > 0 && units[at] != units[length] {
                length = borders[length - 1] as usize;
            }
            length += usize::from(units[at] == units[length]);
            borders[at] = length as u32;
        }
        Self {
            units: units.into(),
            borders: borders.into(),
        }
    }

    /// The units.
    pub fn units(&self) -> &[T] {
        &self.units
    }

    /// The first place of the literal in a text.
    pub fn find(&self, text: &[T]) -> Option<usize> {
        let (first, others) = self.units.split_first()?;
        let (mut from, mut vain) = (0, 0);
        loop {
            let at = from + first.first(&text[from..])?;
            let same = others
                .iter()
                .zip(&text[at + 1..])
                .take_while(|(a, b)| a == b)
                .count();
            if same == others.len() {
                return Some(at);
            }
            from = at + 1;
            vain += same;
            if vain > PATIENCE + from {
                return self.find_forward(&text[from..]).map(|at| from + at);
            }
        }
    }

    /// The same, reading each unit of the text once.
    fn find_forward(&self, text: &[T]) -> Option<usize> {
        let mut length = 0;
        for (at, unit) in text.iter().enumerate() {
            while length > 0 && self.units[length] != *unit {
                length = self.borders[length - 1] as usize;
            }
            length += usize::from(self.units[length] == *unit);
            if length == self.units.len() {
                return Some(at + 1 - length);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text of `length` letters of a small alphabet, the same for each seed.
    fn text(seed: u64, length: usize, letters: u64) -> Vec<u8> {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        (0..length)
            .map(|_| b'a' + (next() % letters) as u8)
            .collect()
    }

    fn slow<T: Unit>(units: &[T], text: &[T]) -> Option<usize> {
        text.windows(units.len()).position(|window| window == units)
    }

    #[test]
    fn a_byte_is_found_at_every_place() {
        for length in 0..40 {
            for at in 0..length {
                let mut text = vec![0x80; length];
                text[at] = 0x7F;
                assert_eq!(find_byte([0x7F], &text), Some(at));
                assert_eq!(find_byte([1, 0x7F], &text), Some(at));
                assert_eq!(find_byte([1, 2, 0x7F], &text), Some(at));
            }
            assert_eq!(find_byte([0, 1, 0x81], &vec![0x80; length]), None);
        }
        // A borrow of a lane reaches the next one, which is later in the text.
        assert_eq!(find_byte([1], &[9, 9, 1, 0, 0, 0, 0, 0]), Some(2));
    }

    #[test]
    fn a_literal_is_found_where_a_simple_search_finds_it() {
        for seed in 0..400 {
            let text = text(seed, 300, 2 + seed % 2);
            for length in [1, 2, 3, 7, 20, 60] {
                let units = &text[seed as usize % 200..][..length];
                assert_eq!(Literal::new(units).find(&text), slow(units, &text));
                assert_eq!(
                    Literal::new(units).find(&text[..150]),
                    slow(units, &text[..150])
                );
                let wide = |units: &[u8]| {
                    units
                        .iter()
                        .map(|unit| u16::from(*unit) << 4)
                        .collect::<Vec<u16>>()
                };
                assert_eq!(
                    Literal::new(&wide(units)).find(&wide(&text)),
                    slow(units, &text)
                );
            }
        }
    }

    #[test]
    fn a_literal_that_almost_matches_everywhere_reads_the_text_once() {
        let text = vec![b'a'; 4_000_000];
        let mut units = vec![b'a'; 1_000_000];
        units.push(b'b');
        // A search that goes back compares 3 * 10^12 units.
        assert_eq!(Literal::new(&units).find(&text), None);
    }
}
