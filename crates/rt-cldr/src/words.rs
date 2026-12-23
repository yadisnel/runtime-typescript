//! The boundaries of words (UAX #29, rules WB1 to WB999).

use crate::properties::Properties;

/// The values of `Word_Break`, in the order of `rt-cldrgen`.
mod class {
    pub const CR: u32 = 1;
    pub const LF: u32 = 2;
    pub const NEWLINE: u32 = 3;
    pub const EXTEND: u32 = 4;
    pub const ZWJ: u32 = 5;
    pub const FORMAT: u32 = 6;
    pub const REGIONAL_INDICATOR: u32 = 7;
    pub const KATAKANA: u32 = 8;
    pub const HEBREW: u32 = 9;
    pub const LETTER: u32 = 10;
    pub const SINGLE_QUOTE: u32 = 11;
    pub const DOUBLE_QUOTE: u32 = 12;
    pub const MID_NUM_LET: u32 = 13;
    pub const MID_LETTER: u32 = 14;
    pub const MID_NUM: u32 = 15;
    pub const NUMERIC: u32 = 16;
    pub const EXTEND_NUM_LET: u32 = 17;
    pub const SPACE: u32 = 18;
}
use class::{
    CR, DOUBLE_QUOTE, EXTEND, EXTEND_NUM_LET, FORMAT, HEBREW, KATAKANA, LETTER, LF, MID_LETTER, MID_NUM, MID_NUM_LET,
    NEWLINE, NUMERIC, REGIONAL_INDICATOR, SINGLE_QUOTE, SPACE, ZWJ,
};

/// What came before.
#[derive(Clone, Debug, Default)]
pub(crate) struct Words {
    /// The class of the last code point; `None` at the start of the text.
    last: Option<u32>,
    /// The classes of the last two code points without the marks and formats after each (WB4).
    seen: (u32, u32),
    /// Whether an odd number of regional indicators ends here.
    odd_flag: bool,
}

/// Whether WB4 leaves the class out.
fn is_ignored(class: u32) -> bool {
    matches!(class, EXTEND | ZWJ | FORMAT)
}

fn is_newline(class: u32) -> bool {
    matches!(class, CR | LF | NEWLINE)
}

/// Whether a segment between two boundaries of words is a word, and not what is between them: it has a letter, a digit or
/// a sign of a script without spaces, or several underscores, as in ICU.
pub fn is_word(segment: impl IntoIterator<Item = u32>) -> bool {
    let mut underscores = 0;
    segment.into_iter().any(|cp| match Properties::of(cp).word() {
        LETTER | HEBREW | NUMERIC | KATAKANA => true,
        EXTEND_NUM_LET => {
            underscores += 1;
            underscores > 1
        }
        0 => char::from_u32(cp).is_some_and(char::is_alphabetic),
        _ => false,
    })
}

impl Words {
    /// Whether a boundary comes before `cp`, the next code point; never at the start of the text. `after` gives the code
    /// points after `cp`.
    pub(crate) fn breaks_before<I: Iterator<Item = u32>>(&mut self, cp: u32, after: impl Fn() -> I) -> bool {
        let next = Properties::of(cp);
        let class = next.word();
        let last = self.last.replace(class);
        if is_ignored(class) && last.is_some_and(|last| !is_newline(last)) {
            return false;
        }
        let breaks = match last {
            None => false,
            Some(CR) if class == LF => false,
            Some(last) if is_newline(last) || is_newline(class) => true,
            Some(ZWJ) if next.is_pictographic() => false,
            Some(SPACE) if class == SPACE => false,
            Some(_) => {
                let ahead = || after().map(|cp| Properties::of(cp).word()).find(|class| !is_ignored(*class));
                self.breaks(class, ahead)
            }
        };
        self.seen = (self.seen.1, class);
        self.odd_flag = class == REGIONAL_INDICATOR && !self.odd_flag;
        breaks
    }

    /// The rules from WB5 on, between what came before and a code point of the class `next`.
    fn breaks(&self, next: u32, ahead: impl Fn() -> Option<u32>) -> bool {
        let joins = match (self.seen.1, next) {
            (LETTER | HEBREW | NUMERIC, LETTER | HEBREW | NUMERIC | EXTEND_NUM_LET)
            | (KATAKANA | EXTEND_NUM_LET, KATAKANA | EXTEND_NUM_LET)
            | (EXTEND_NUM_LET, LETTER | HEBREW | NUMERIC)
            | (HEBREW, SINGLE_QUOTE) => true,
            (HEBREW, DOUBLE_QUOTE) => ahead() == Some(HEBREW),
            (LETTER | HEBREW, MID_LETTER | MID_NUM_LET | SINGLE_QUOTE) => matches!(ahead(), Some(LETTER | HEBREW)),
            (NUMERIC, MID_NUM | MID_NUM_LET | SINGLE_QUOTE) => ahead() == Some(NUMERIC),
            (DOUBLE_QUOTE, HEBREW) => self.seen.0 == HEBREW,
            (MID_LETTER | MID_NUM_LET | SINGLE_QUOTE, LETTER | HEBREW) => matches!(self.seen.0, LETTER | HEBREW),
            (MID_NUM | MID_NUM_LET | SINGLE_QUOTE, NUMERIC) => self.seen.0 == NUMERIC,
            (REGIONAL_INDICATOR, REGIONAL_INDICATOR) => self.odd_flag,
            _ => false,
        };
        !joins
    }
}
