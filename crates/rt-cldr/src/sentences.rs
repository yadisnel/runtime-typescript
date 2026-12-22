//! The boundaries of sentences (UAX #29, rules SB1 to SB998).

use crate::properties::Properties;

/// The values of `Sentence_Break`, in the order of `rt-cldrgen`.
mod class {
    pub const CR: u32 = 1;
    pub const LF: u32 = 2;
    pub const SEP: u32 = 3;
    pub const EXTEND: u32 = 4;
    pub const FORMAT: u32 = 5;
    pub const SP: u32 = 6;
    pub const LOWER: u32 = 7;
    pub const UPPER: u32 = 8;
    pub const O_LETTER: u32 = 9;
    pub const NUMERIC: u32 = 10;
    pub const A_TERM: u32 = 11;
    pub const S_CONTINUE: u32 = 12;
    pub const S_TERM: u32 = 13;
    pub const CLOSE: u32 = 14;
}
use class::{A_TERM, CLOSE, CR, EXTEND, FORMAT, LF, LOWER, NUMERIC, O_LETTER, S_CONTINUE, S_TERM, SEP, SP, UPPER};

/// How far the end of a sentence has gone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum End {
    #[default]
    None,
    /// After the terminator.
    Term,
    /// After closing punctuation.
    Close,
    /// After spaces.
    Space,
}

/// What came before, without the marks and formats (SB5).
#[derive(Clone, Debug, Default)]
pub(crate) struct Sentences {
    /// The class of the last code point; `None` at the start of the text.
    last: Option<u32>,
    end: End,
    /// Whether the terminator is a full stop, which may be of an abbreviation, and whether it follows a cased letter.
    full_stop: (bool, bool),
}

fn is_separator(class: u32) -> bool {
    matches!(class, CR | LF | SEP)
}

impl Sentences {
    /// Whether a boundary comes before `cp`, the next code point; never at the start of the text. `after` gives the code
    /// points after `cp`.
    pub(crate) fn breaks_before<I: Iterator<Item = u32>>(&mut self, cp: u32, after: impl Fn() -> I) -> bool {
        let next = Properties::of(cp).sentence();
        if matches!(next, EXTEND | FORMAT) && self.last.is_some_and(|last| !is_separator(last)) {
            return false;
        }
        let breaks = match self.last {
            None => false,
            Some(CR) if next == LF => false,
            Some(last) if is_separator(last) => true,
            Some(_) => self.end != End::None && self.breaks(next, after),
        };
        self.end = match (next, self.end) {
            (A_TERM | S_TERM, _) => {
                self.full_stop = (next == A_TERM, matches!(self.last, Some(UPPER | LOWER)));
                End::Term
            }
            (CLOSE, End::Term | End::Close) => End::Close,
            (SP, End::Term | End::Close | End::Space) => End::Space,
            _ => End::None,
        };
        self.last = Some(next);
        breaks
    }

    /// The rules from SB6 on, after a terminator, between what came before and a code point of the class `next`.
    fn breaks<I: Iterator<Item = u32>>(&self, next: u32, after: impl Fn() -> I) -> bool {
        let (full_stop, after_letter) = self.full_stop;
        match next {
            NUMERIC if full_stop && self.end == End::Term => return false,
            UPPER if full_stop && after_letter && self.end == End::Term => return false,
            S_CONTINUE | A_TERM | S_TERM | SP | CR | LF | SEP => return false,
            CLOSE if self.end != End::Space => return false,
            _ => {}
        }
        // SB8: an abbreviation, when the next letter is a lowercase one.
        let ends = |class: &u32| matches!(*class, O_LETTER | UPPER | LOWER | CR | LF | SEP | S_TERM | A_TERM);
        let classes = || std::iter::once(next).chain(after().map(|cp| Properties::of(cp).sentence()));
        !(full_stop && classes().find(ends) == Some(LOWER))
    }
}
