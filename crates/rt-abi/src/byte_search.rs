//! The search of bytes in others and the comparison that takes the same time whatever they are (024 FR-001 and FR-005).

use std::hint::black_box;

/// How many bytes are compared at once with the one that is looked for.
const LANES: usize = 32;

/// The first place of `byte`.
#[must_use]
pub fn index_of_byte(bytes: &[u8], byte: u8) -> Option<usize> {
    let (blocks, _) = bytes.as_chunks::<LANES>();
    // Without an exit in the middle of a block, the compiler compares it with vector instructions.
    let has_it = |block: &[u8; LANES]| block.iter().fold(0, |found, other| found | u8::from(*other == byte)) != 0;
    let skipped = blocks.iter().position(has_it).unwrap_or(blocks.len()) * LANES;
    bytes[skipped..].iter().position(|other| *other == byte).map(|at| skipped + at)
}

/// Where the greatest suffix of `needle` starts and its period, with the bytes in their order or in the opposite one.
fn greatest_suffix(needle: &[u8], reversed: bool) -> (usize, usize) {
    let (mut start, mut other, mut matched, mut period) = (0, 1, 0, 1);
    while let Some(byte) = needle.get(other + matched) {
        let held = needle[start + matched];
        if *byte == held {
            matched += 1;
            if matched == period {
                other += period;
                matched = 0;
            }
        } else if (*byte < held) != reversed {
            other += matched + 1;
            matched = 0;
            period = other - start;
        } else {
            start = other;
            other += 1;
            matched = 0;
            period = 1;
        }
    }
    (start, period)
}

/// The first place of `needle`, 0 for an empty one: the two-way algorithm of Crochemore and Perrin, which compares each
/// byte a bounded number of times and keeps nothing of the needle in memory.
#[must_use]
pub fn index_of(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    let length = needle.len();
    let (first, second) = (greatest_suffix(needle, false), greatest_suffix(needle, true));
    let (middle, period) = if first.0 > second.0 { first } else { second };
    let Some(critical) = needle.get(middle) else { return Some(0) };
    // Only a needle that repeats itself remembers what a shift leaves matched.
    let repeats = needle[..middle] == needle[period..period + middle];
    let shift = if repeats { period } else { middle.max(length - middle) + 1 };
    let (mut at, mut known) = (0, 0);
    while at + length <= bytes.len() {
        if known == 0 {
            at += index_of_byte(&bytes[at + middle..], *critical)?;
        }
        let window = bytes.get(at..at + length)?;
        let differs = |place: &usize| window[*place] != needle[*place];
        if let Some(place) = (middle.max(known)..length).find(differs) {
            at += place - middle + 1;
            known = 0;
        } else if (known..middle).rev().any(|place| differs(&place)) {
            at += shift;
            known = if repeats { length - period } else { 0 };
        } else {
            return Some(at);
        }
    }
    None
}

/// Whether two slices of the same length are equal, in a time that depends only on it.
#[must_use]
pub fn same(one: &[u8], other: &[u8]) -> bool {
    let differences = one.iter().zip(other).fold(0, |all, (a, b)| all | (a ^ b));
    one.len() == other.len() && black_box(differences) == 0
}
