//! The structural index of a text: where each of its tokens starts.

use crate::arch::Platform;
use crate::error::{Problem, SyntaxError};

/// How many bytes are classified at the same time, one bit of a mask for each.
pub(crate) const BLOCK: usize = 64;

/// The classes of the bytes of a block. Bit `i` is for byte `i`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Masks {
    /// `"`
    pub quote: u64,
    /// `\`
    pub backslash: u64,
    /// `{`, `}`, `[`, `]`, `:` and `,`
    pub operator: u64,
    /// Space, tab, line feed and carriage return.
    pub space: u64,
    /// Bytes under 0x20.
    pub control: u64,
}

/// The positions of the operators of a text, of the quotes that open and close its strings, and of the first byte of
/// everything else outside them.
///
/// The index ends where the text stops being JSON for a reason that shows without its grammar. The reader finds that
/// error when it gets there, so an earlier one comes first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Index {
    pub(crate) marks: Vec<u32>,
    pub(crate) fault: Option<SyntaxError>,
}

impl Index {
    /// Where each token starts.
    #[must_use]
    pub fn marks(&self) -> &[u32] {
        &self.marks
    }

    /// Indexes a string of the program.
    ///
    /// # Errors
    ///
    /// [`Problem::TooLong`] when the text has 4 GiB or more.
    pub fn new(text: &[u8]) -> Result<Self, SyntaxError> {
        Self::with(Platform::detect(), text)
    }

    /// Indexes bytes from outside, which have to be UTF-8.
    ///
    /// # Errors
    ///
    /// Those of [`Index::new`], and [`Problem::Utf8`].
    pub fn from_bytes(text: &[u8]) -> Result<Self, SyntaxError> {
        std::str::from_utf8(text).map_err(|e| SyntaxError::new(Problem::Utf8, e.valid_up_to()))?;
        Self::new(text)
    }

    pub(crate) fn with(platform: Platform, text: &[u8]) -> Result<Self, SyntaxError> {
        if u32::try_from(text.len()).is_err() {
            return Err(SyntaxError::new(Problem::TooLong, 0));
        }
        // One token for every four bytes is more than most texts have.
        let mut walk =
            Walk { index: Self { marks: Vec::with_capacity(text.len() / 4 + 1), fault: None }, ..Walk::default() };
        platform.walk(text, &mut walk);
        Ok(walk.finish())
    }
}

/// The state that goes from one block to the next.
#[derive(Default)]
pub(crate) struct Walk {
    index: Index,
    /// Whether the last byte was a backslash that escapes the next one.
    escaping: bool,
    /// All ones inside a string.
    in_string: u64,
    /// 1 when the last byte belongs to a number, a literal or anything else outside a string.
    in_scalar: u64,
}

impl Walk {
    /// Adds the tokens of a block that starts at `base`. Whether to go on.
    #[inline]
    pub fn block(&mut self, base: u32, m: Masks) -> bool {
        let quotes = m.quote & !self.escaped(m.backslash);
        // From each opening quote to the byte before its closing one.
        let strings = prefix_xor(quotes) ^ self.in_string;
        self.in_string = 0u64.wrapping_sub(strings >> 63);
        let scalars = !(m.operator | m.space | quotes | strings);
        let starts = scalars & !(scalars << 1 | self.in_scalar);
        self.in_scalar = scalars >> 63;
        let marks = quotes | starts | (m.operator & !strings);
        let faults = m.control & strings;
        if faults == 0 {
            self.push(base, marks);
            return true;
        }
        let at = faults.trailing_zeros();
        self.push(base, marks & ((1 << at) - 1));
        self.index.fault = Some(SyntaxError::new(Problem::Control, (base + at) as usize));
        false
    }

    /// The bytes that follow a backslash that is not itself escaped.
    #[inline]
    fn escaped(&mut self, backslash: u64) -> u64 {
        let mut escaped = u64::from(self.escaping);
        let mut rest = backslash & !escaped;
        self.escaping = false;
        while rest != 0 {
            let first = rest.isolate_lowest_one();
            self.escaping = first >> 63 == 1;
            escaped |= first << 1;
            rest &= !(first | first << 1);
        }
        escaped
    }

    #[inline]
    fn push(&mut self, base: u32, mut marks: u64) {
        let all = &mut self.index.marks;
        let before = all.len();
        all.resize(before + marks.count_ones() as usize, 0);
        for place in &mut all[before..] {
            *place = base + marks.trailing_zeros();
            marks &= marks.wrapping_sub(1);
        }
    }

    fn finish(mut self) -> Index {
        if self.in_string != 0 && self.index.fault.is_none() {
            // Nothing is marked inside a string, so the last mark is its quote.
            let at = self.index.marks.last().map_or(0, |&at| at as usize);
            self.index.fault = Some(SyntaxError::new(Problem::OpenString, at));
        }
        self.index
    }
}

/// Bit `i` of the result is the exclusive or of the bits 0 to `i`.
#[inline]
fn prefix_xor(mut bits: u64) -> u64 {
    for shift in [1, 2, 4, 8, 16, 32] {
        bits ^= bits << shift;
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_code(text: &[u8]) -> Index {
        let all = Platform::all();
        let index = Index::with(all[0], text).expect("a short text");
        for &platform in &all[1..] {
            assert_eq!(Index::with(platform, text).as_ref(), Ok(&index), "{platform:?}: {text:x?}");
        }
        index
    }

    #[test]
    fn tokens_are_marked_where_they_start() {
        let index = every_code(br#" {"a\"[":[12,true] ,"":"x"1}"#);
        assert_eq!(index.marks, [1, 2, 7, 8, 9, 10, 12, 13, 17, 19, 20, 21, 22, 23, 25, 26, 27]);
        assert_eq!(index.fault, None);
    }

    #[test]
    fn every_code_gives_the_same_index() {
        let pieces: [&[u8]; 12] = [
            b"\"",
            b"\\",
            b"\\\\",
            b"{",
            b"],",
            b":",
            b" ",
            b"\n",
            b"ab",
            b"\xe2\x82\xac",
            b"\0",
            b"0123456789 abcdef",
        ];
        let mut seed = 1u32;
        for _ in 0..20_000 {
            let mut text = Vec::new();
            for _ in 0..60 {
                seed = seed.wrapping_mul(0x0801_3a25).wrapping_add(0x3039);
                // The byte 0 ends most strings with an error, so it is one piece in 200.
                let piece = match seed >> 16 & 0xff {
                    0 => 10,
                    n => (n % 10) as usize,
                };
                text.extend_from_slice(pieces[piece]);
                if seed >> 24 == 7 {
                    text.extend_from_slice(pieces[11]);
                }
            }
            every_code(&text);
            assert_eq!(every_code(&text), by_hand(&text));
        }
    }

    /// The index of a text, byte by byte.
    fn by_hand(text: &[u8]) -> Index {
        let (mut marks, mut open, mut escaped, mut scalar) = (Vec::new(), None, false, false);
        for (at, &b) in (0u32..).zip(text) {
            let quote = b == b'"' && !escaped;
            if open.is_some() && b < 0x20 {
                return Index { marks, fault: Some(SyntaxError::new(Problem::Control, at as usize)) };
            }
            let other = open.is_none() && !quote && !b"{}[]:, \t\n\r".contains(&b);
            if quote || (open.is_none() && b"{}[]:,".contains(&b)) || (other && !scalar) {
                marks.push(at);
            }
            if quote {
                open = if open.is_some() { None } else { Some(at as usize) };
            }
            scalar = other;
            escaped = b == b'\\' && !escaped;
        }
        Index { marks, fault: open.map(|at| SyntaxError::new(Problem::OpenString, at)) }
    }
}
