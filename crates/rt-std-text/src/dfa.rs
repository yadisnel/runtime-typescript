//! The automata of `re`: the compiler makes their tables, which are bytes of read-only memory, and a search
//! reads each character of the text at most twice.
//!
//! A first automaton reads the text forwards until it knows the end of the match that `RegExp` would give; a second one
//! reads backwards from there to its start. The text is WTF-8. Its characters are UTF-16 units, or code points with the
//! flags `u` and `v`.
//!
//! ```
//! use rt_std_text::dfa::{Dfa, Place, compile};
//!
//! let tables = compile(br"\d{4}-\d\d", b"").unwrap().unwrap();
//! let dfa = Dfa::new(&tables).unwrap();
//! let found = dfa.find(b"on 2026-12", Place::START).unwrap();
//! assert_eq!((found.start.unit(), found.end.unit()), (3, 10));
//! ```

mod build;
mod classes;
mod nodes;

use std::ops::Range;

pub use build::compile;

/// The words before the classes of the bytes: the flags, the classes, the ranges, the cells of both automata, and those
/// of the pairs.
const HEADER: usize = 6;
const BYTES: usize = 256;
const WORD: usize = size_of::<u32>();

/// The text is read by code points.
const POINTS: u32 = 1;
/// The match begins where the search does.
const STICKY: u32 = 1 << 1;

/// In a cell, whether the text matches before the character of the cell. The bits above it are the next state, as the
/// place of its first cell.
const MATCH: u32 = 1;
/// The state from which nothing matches.
const DEAD: usize = 0;

/// In a cell of a pair of bytes, whether the text matches before the first one and before the second one. The bits
/// under them are the next state, as the place of its first cell of pairs.
const MATCH_FIRST: u32 = 1 << 31;
const MATCH_SECOND: u32 = 1 << 30;
/// The bytes of the pairs read at once, and the high bit of each one.
const CHUNK: usize = 8;
const NOT_ASCII: u64 = (u64::MAX / 0xFF) << 7;
/// The chunks that have to leave the state as it was before the search expects the next one to do it too.
const CALM: usize = 2;

/// The characters read at once while the automaton stays in a state.
const STEP: usize = 4;

/// A place of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    byte: usize,
    unit: usize,
    /// Whether it is between the two units of the character at `byte`.
    is_half: bool,
}

impl Place {
    /// The start of every text.
    pub const START: Self = Self { byte: 0, unit: 0, is_half: false };

    /// The UTF-16 units before it.
    #[must_use]
    pub const fn unit(self) -> usize {
        self.unit
    }

    /// The bytes before it, and whether it is in the middle of the character that begins there.
    #[must_use]
    pub const fn byte(self) -> (usize, bool) {
        (self.byte, self.is_half)
    }

    const fn after(self, bytes: usize, units: usize) -> Self {
        Self { byte: self.byte + bytes, unit: self.unit + units, is_half: false }
    }
}

type Words<'t> = &'t [[u8; WORD]];

/// The automata of a pattern, in the tables that [`compile`] made.
#[derive(Debug, Clone, Copy)]
pub struct Dfa<'t> {
    flags: u32,
    /// The class of each byte of ASCII. The other bytes have that of the ends of the text.
    bytes: &'t [u8; BYTES],
    /// The first state of each automaton after a character of each class.
    forward_starts: Words<'t>,
    backward_starts: Words<'t>,
    /// The first character of each range, and its class.
    ranges: Words<'t>,
    forward: Words<'t>,
    backward: Words<'t>,
    /// The forward automaton by pairs of bytes of ASCII; empty when it would be too large.
    pairs: Words<'t>,
}

const fn number(word: [u8; WORD]) -> usize {
    u32::from_le_bytes(word) as usize
}

impl<'t> Dfa<'t> {
    /// Reads the tables; none when their length is not that of an automaton.
    #[must_use]
    pub fn new(tables: &'t [u8]) -> Option<Self> {
        let (header, rest) = tables.split_first_chunk::<{ HEADER * WORD }>()?;
        let (bytes, rest) = rest.split_first_chunk::<BYTES>()?;
        let (rest, []) = rest.as_chunks::<WORD>() else { return None };
        let header = header.as_chunks::<WORD>().0;
        let (classes, ranges) = (number(header[1]), number(header[2]));
        let (forward_starts, rest) = rest.split_at_checked(classes)?;
        let (backward_starts, rest) = rest.split_at_checked(classes)?;
        let (ranges, rest) = rest.split_at_checked(ranges * 2)?;
        let (forward, rest) = rest.split_at_checked(number(header[3]))?;
        let (backward, pairs) = rest.split_at_checked(number(header[4]))?;
        (pairs.len() == number(header[5])).then_some(Self {
            flags: u32::from_le_bytes(header[0]),
            bytes,
            forward_starts,
            backward_starts,
            ranges,
            forward,
            backward,
            pairs,
        })
    }

    /// The place with these units before it; none past the end of the text. With the flags `u` and `v` a place between
    /// the halves of a character is that of the character.
    #[must_use]
    pub fn place(&self, text: &[u8], unit: usize) -> Option<Place> {
        let mut place = Place::START;
        while place.unit < unit {
            let (point, length) = decode(text, place.byte)?;
            let units = 1 + usize::from(is_pair(point));
            if place.unit + units > unit {
                let is_half = !self.has(POINTS);
                return Some(Place { is_half, unit: place.unit + usize::from(is_half), ..place });
            }
            place = place.after(length, units);
        }
        Some(place)
    }

    /// The place of the unit `unit`, whose character is at `byte`; `is_second` is whether it is the second one of the
    /// character. It is the one that [`Dfa::place`] looks for.
    pub(crate) const fn place_at(&self, byte: usize, unit: usize, is_second: bool) -> Place {
        let is_half = is_second && !self.has(POINTS);
        Place { byte, unit: if is_second && !is_half { unit - 1 } else { unit }, is_half }
    }

    /// Whether the pattern matches from a place on.
    #[must_use]
    pub fn test(&self, text: &[u8], from: Place) -> bool {
        self.end(text, from, true).0.is_some()
    }

    /// The first match from a place on.
    #[must_use]
    pub fn find(&self, text: &[u8], from: Place) -> Option<Range<Place>> {
        self.first(text, from).map(|(found, _)| found)
    }

    /// The same, with the place where the search ended.
    fn first(&self, text: &[u8], from: Place) -> Option<(Range<Place>, Place)> {
        let (end, read) = self.end(text, from, false);
        let end = end?;
        let start = if self.has(STICKY) { from } else { self.start(text, from, end)? };
        Some((start..end, read))
    }

    /// The first match from `from` on, which moves to where the next search starts, and the bytes that this one read.
    pub(crate) fn take(&self, text: &[u8], from: &mut Option<Place>) -> Option<(Range<Place>, usize)> {
        let start = (*from)?;
        let (found, read) = self.first(text, start)?;
        // After the empty text the search goes on from the next character.
        *from = if found.is_empty_text() { self.next(text, found.end).map(|next| next.1) } else { Some(found.end) };
        Some((found, read.byte - start.byte))
    }

    /// The matches of a text from a place on, one after another.
    pub fn matches<'s>(&self, text: &'s [u8], from: Place) -> impl Iterator<Item = Range<Place>> + use<'t, 's> {
        let dfa = *self;
        let mut from = Some(from);
        std::iter::from_fn(move || dfa.take(text, &mut from).map(|(found, _)| found))
    }

    const fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    /// The class of the ends of the text.
    const fn edge(&self) -> usize {
        self.forward_starts.len() - 1
    }

    fn class(&self, character: u32) -> usize {
        let ranges = self.ranges.as_chunks::<2>().0;
        let after = ranges.partition_point(|[first, _]| number(*first) <= character as usize);
        // The first range begins at zero.
        number(ranges[after - 1][1])
    }

    fn class_or_edge(&self, character: Option<(u32, Place)>) -> usize {
        character.map_or_else(|| self.edge(), |(character, _)| self.class(character))
    }

    /// The character after a place, and the place after it.
    fn next(&self, text: &[u8], at: Place) -> Option<(u32, Place)> {
        let (point, length) = decode(text, at.byte)?;
        if self.has(POINTS) || !is_pair(point) {
            return Some((point, at.after(length, 1 + usize::from(is_pair(point)))));
        }
        let [high, low] = halves(point);
        Some(if at.is_half {
            (low, at.after(length, 1))
        } else {
            (high, Place { unit: at.unit + 1, is_half: true, ..at })
        })
    }

    /// The character before a place, and the place before it.
    fn previous(&self, text: &[u8], at: Place) -> Option<(u32, Place)> {
        if at.is_half {
            let [high, _] = halves(decode(text, at.byte)?.0);
            return Some((high, Place { unit: at.unit - 1, is_half: false, ..at }));
        }
        let byte = text[..at.byte].iter().rposition(|byte| byte & 0xC0 != 0x80)?;
        let (point, _) = decode(text, byte)?;
        if !is_pair(point) {
            return Some((point, Place { byte, unit: at.unit - 1, is_half: false }));
        }
        let is_half = !self.has(POINTS);
        let character = if is_half { halves(point)[1] } else { point };
        Some((character, Place { byte, unit: at.unit - if is_half { 1 } else { 2 }, is_half }))
    }

    /// The end of the first match from a place, and where the search ended; with `any`, that of any beginning of it
    /// that matches.
    fn end(&self, text: &[u8], from: Place, any: bool) -> (Option<Place>, Place) {
        let mut state = number(self.forward_starts[self.class_or_edge(self.previous(text, from))]);
        let (mut at, mut end) = (from, None);
        loop {
            if !at.is_half {
                if !self.pairs.is_empty() {
                    (at, state) = self.run_pairs(text, at, state, &mut end, any);
                }
                (at, state) = self.run(text, at, state, &mut end);
            }
            if state == DEAD || any && end.is_some() {
                return (end, at);
            }
            let next = self.next(text, at);
            let cell = number(self.forward[state + self.class_or_edge(next)]);
            if cell & MATCH as usize != 0 {
                end = Some(at);
            }
            let Some((_, after)) = next else { return (end, at) };
            (at, state) = (after, cell >> 1);
        }
    }

    /// The same as [`Dfa::run`] by pairs, for chunks of bytes of ASCII: the table is read half the times.
    fn run_pairs(&self, text: &[u8], from: Place, state: usize, end: &mut Option<Place>, any: bool) -> (Place, usize) {
        let width = self.forward_starts.len();
        let class = |byte: u8| usize::from(self.bytes[usize::from(byte)]);
        let cell = |state: usize, [one, other]: [u8; 2]| {
            u32::from_le_bytes(self.pairs[state + class(one) * width + class(other)])
        };
        let (mut at, mut calm) = (from.byte, 0);
        let mut state = state * width;
        for chunk in text[at..].as_chunks::<CHUNK>().0 {
            if u64::from_le_bytes(*chunk) & NOT_ASCII != 0 {
                break;
            }
            let pairs = chunk.as_chunks::<2>().0;
            if calm >= CALM {
                // These reads do not wait for each other.
                if pairs.iter().all(|pair| cell(state, *pair) as usize == state) {
                    at += CHUNK;
                    continue;
                }
                calm = 0;
            }
            let before = state;
            for pair in pairs {
                let mut next = cell(state, *pair);
                if next >= MATCH_SECOND {
                    let last = at - from.byte + usize::from(next & MATCH_SECOND != 0);
                    *end = Some(from.after(last, last));
                    next &= MATCH_SECOND - 1;
                }
                state = next as usize;
                at += 2;
            }
            if state == DEAD || any && end.is_some() {
                break;
            }
            calm = if state == before { calm + 1 } else { 0 };
        }
        (from.after(at - from.byte, at - from.byte), state / width)
    }

    /// Reads bytes of ASCII, and gives where it stops and in which state.
    fn run(&self, text: &[u8], from: Place, mut state: usize, end: &mut Option<Place>) -> (Place, usize) {
        let mut at = from.byte;
        while let Some(byte) = text.get(at).filter(|byte| byte.is_ascii())
            && state != DEAD
        {
            let row = &self.forward[state..][..self.forward_starts.len()];
            let cell = row[usize::from(self.bytes[usize::from(*byte)])];
            let (matches, next) = (number(cell) & MATCH as usize != 0, number(cell) >> 1);
            let first = at;
            at += 1;
            if next == state {
                // The cell of a byte that is not ASCII leads to no state, so it is never this one.
                let stays = |four: &[u8; STEP]| {
                    four.iter().all(|byte| row[usize::from(self.bytes[usize::from(*byte)])] == cell)
                };
                at += STEP * text[at..].as_chunks::<STEP>().0.iter().take_while(|four| stays(four)).count();
            }
            if matches {
                let last = if next == state { at - 1 } else { first };
                *end = Some(from.after(last - from.byte, last - from.byte));
            }
            state = next;
        }
        (from.after(at - from.byte, at - from.byte), state)
    }

    /// The first place from `from` on where a match with this end begins.
    fn start(&self, text: &[u8], from: Place, end: Place) -> Option<Place> {
        let mut state = number(self.backward_starts[self.class_or_edge(self.next(text, end))]);
        let (mut at, mut start) = (end, None);
        while state != DEAD {
            let previous = self.previous(text, at);
            let cell = number(self.backward[state + self.class_or_edge(previous)]);
            if cell & MATCH as usize != 0 {
                start = Some(at);
            }
            let Some((_, before)) = previous.filter(|_| at != from) else { break };
            (at, state) = (before, cell >> 1);
        }
        start
    }
}

/// Whether a match is of no character.
trait EmptyText {
    fn is_empty_text(&self) -> bool;
}

impl EmptyText for Range<Place> {
    fn is_empty_text(&self) -> bool {
        self.start == self.end
    }
}

/// Whether a code point is two units.
const fn is_pair(point: u32) -> bool {
    point > 0xFFFF
}

/// The two units of a code point.
const fn halves(point: u32) -> [u32; 2] {
    let offset = point - 0x1_0000;
    [0xD800 | offset >> 10, 0xDC00 | offset & 0x3FF]
}

/// The code point at a byte, and its bytes.
fn decode(text: &[u8], at: usize) -> Option<(u32, usize)> {
    let (&first, rest) = text.get(at..)?.split_first()?;
    let (others, lead) = match first {
        0..0x80 => (0, first),
        0x80..0xE0 => (1, first & 0x1F),
        0xE0..0xF0 => (2, first & 0xF),
        _ => (3, first & 7),
    };
    let others = rest.get(..others)?;
    let point = others.iter().fold(u32::from(lead), |point, byte| point << 6 | u32::from(byte & 0x3F));
    Some((point, 1 + others.len()))
}
