//! The characters of a pattern in classes: those of one class are the same for every part of it.

use std::collections::{BTreeSet, HashMap};
use std::ops::RangeInclusive;

use rt_std_lang::regexp::{Assertion, Shape};

/// What the conditions of a pattern ask of the character at each side of a place. A bit is set only when the pattern
/// asks for it.
pub type Kind = u8;
/// The end of the text.
const EDGE: Kind = 1;
/// A terminator of a line.
const LINE: Kind = 1 << 1;
/// `\w`.
const WORD: Kind = 1 << 2;
/// `\w` with the flags `i` and `u`.
const FOLDED_WORD: Kind = 1 << 3;

/// A class of a character is a byte.
const MAX_CLASSES: usize = 255;

type Ranges = [RangeInclusive<u32>];

const LINES: [RangeInclusive<u32>; 3] = [0x0A..=0x0A, 0x0D..=0x0D, 0x2028..=0x2029];
const WORDS: [RangeInclusive<u32>; 4] = [0x30..=0x39, 0x41..=0x5A, 0x5F..=0x5F, 0x61..=0x7A];
/// The long s and the sign of the kelvin fold to `s` and `k`.
const FOLDED: [RangeInclusive<u32>; 6] =
    [0x30..=0x39, 0x41..=0x5A, 0x5F..=0x5F, 0x61..=0x7A, 0x17F..=0x17F, 0x212A..=0x212A];

/// The kinds that a condition reads.
const fn read_by(assertion: Assertion) -> Kind {
    match assertion {
        Assertion::TextStart | Assertion::TextEnd => EDGE,
        Assertion::LineStart | Assertion::LineEnd => EDGE | LINE,
        Assertion::Word { folded: false, .. } => WORD,
        Assertion::Word { folded: true, .. } => FOLDED_WORD,
    }
}

/// Whether a condition holds between two characters.
pub const fn holds(assertion: Assertion, left: Kind, right: Kind) -> bool {
    let asked = read_by(assertion);
    match assertion {
        Assertion::TextStart | Assertion::LineStart => left & asked != 0,
        Assertion::TextEnd | Assertion::LineEnd => right & asked != 0,
        Assertion::Word { inverted, .. } => ((left ^ right) & asked != 0) != inverted,
    }
}

pub struct Classes<'s> {
    /// The first character of each range, and its class.
    pub ranges: Vec<(u32, u8)>,
    /// The kind of each class. The last one is that of the ends of the text.
    pub kinds: Vec<Kind>,
    /// For each set of characters of the pattern, whether it has each class.
    sets: HashMap<&'s Ranges, Vec<bool>>,
}

impl<'s> Classes<'s> {
    /// The classes of a pattern; none when they are too many.
    pub fn of(shape: &'s Shape) -> Option<Self> {
        let mut sets: HashMap<&'s Ranges, Vec<bool>> = HashMap::new();
        let mut asked: Kind = 0;
        let mut left = vec![shape];
        while let Some(shape) = left.pop() {
            match shape {
                Shape::Chars(set) => drop(sets.insert(set, Vec::new())),
                Shape::Cat(parts) | Shape::Alt(parts) => left.extend(parts),
                Shape::Repeat { body, .. } => left.push(body),
                Shape::Assertion(assertion) => asked |= read_by(*assertion),
            }
        }
        let special: [(Kind, &Ranges); 3] = [(LINE, &LINES), (WORD, &WORDS), (FOLDED_WORD, &FOLDED)];
        let special = special.into_iter().filter(|(kind, _)| asked & kind != 0).collect::<Vec<_>>();
        let all = sets.keys().copied().chain(special.iter().map(|(_, set)| *set));
        let limits = all.flatten().flat_map(|range| [*range.start(), range.end() + 1]);
        let firsts: BTreeSet<u32> = limits.chain([0]).collect();

        let mut classes = Self { ranges: Vec::new(), kinds: Vec::new(), sets };
        let mut known: HashMap<(Vec<bool>, Kind), u8> = HashMap::new();
        let order: Vec<&'s Ranges> = classes.sets.keys().copied().collect();
        for first in firsts {
            let members: Vec<bool> = order.iter().map(|set| has(set, first)).collect();
            let kind = special.iter().filter(|(_, set)| has(set, first)).fold(0, |all, (kind, _)| all | kind);
            let new = u8::try_from(known.len()).ok().filter(|new| usize::from(*new) < MAX_CLASSES - 1)?;
            let class = *known.entry((members.clone(), kind)).or_insert(new);
            if class == new {
                classes.kinds.push(kind);
                for (set, member) in order.iter().zip(members) {
                    classes.sets.entry(set).or_default().push(member);
                }
            }
            classes.ranges.push((first, class));
        }
        classes.kinds.push(EDGE & asked);
        Some(classes)
    }

    /// Whether a set of the pattern has a class.
    pub fn has(&self, set: &Ranges, class: usize) -> bool {
        self.sets[set][class]
    }

    /// The class of a character.
    pub fn class(&self, character: u32) -> u8 {
        self.ranges[self.ranges.partition_point(|range| range.0 <= character) - 1].1
    }
}

fn has(set: &Ranges, character: u32) -> bool {
    let at = set.partition_point(|range| *range.end() < character);
    set.get(at).is_some_and(|range| range.contains(&character))
}
