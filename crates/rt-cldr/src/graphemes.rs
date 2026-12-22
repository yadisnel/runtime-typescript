//! The boundaries of extended grapheme clusters (UAX #29, rules GB1 to GB999), one code point at a time.

use crate::properties::Properties;

/// The values of `Grapheme_Cluster_Break`, in the order of `rt-cldrgen`.
mod class {
    pub const CR: u32 = 1;
    pub const LF: u32 = 2;
    pub const CONTROL: u32 = 3;
    pub const EXTEND: u32 = 4;
    pub const ZWJ: u32 = 5;
    pub const REGIONAL_INDICATOR: u32 = 6;
    pub const PREPEND: u32 = 7;
    pub const SPACING_MARK: u32 = 8;
    pub const L: u32 = 9;
    pub const V: u32 = 10;
    pub const T: u32 = 11;
    pub const LV: u32 = 12;
    pub const LVT: u32 = 13;
}

/// The values of `Indic_Conjunct_Break`.
const CONSONANT: u32 = 1;
const LINKER: u32 = 2;
const EXTEND: u32 = 3;

/// What a sequence that ends here can still join.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Open {
    #[default]
    Nothing,
    /// A consonant, or a pictograph, with the marks after it.
    Started,
    /// The same, and then a linker or a joiner: the next consonant or pictograph joins it.
    Joined,
}

/// What came before.
#[derive(Clone, Debug, Default)]
pub(crate) struct Graphemes {
    /// The class of the last code point; `None` at the start of the text.
    last: Option<u32>,
    conjunct: Open,
    pictograph: Open,
    /// Whether an odd number of regional indicators ends here.
    odd_flag: bool,
}

impl Graphemes {
    /// Whether a boundary comes before `cp`, the next code point; never at the start of the text.
    pub(crate) fn breaks_before(&mut self, cp: u32) -> bool {
        let next = Properties::of(cp);
        let breaks = self.last.is_some_and(|last| self.breaks(last, next));
        let class = next.grapheme();
        self.last = Some(class);
        self.conjunct = match (next.conjunct(), self.conjunct) {
            (CONSONANT, _) => Open::Started,
            (LINKER, Open::Started | Open::Joined) => Open::Joined,
            (EXTEND, open) => open,
            _ => Open::Nothing,
        };
        self.pictograph = match (class, self.pictograph) {
            (class::EXTEND, open @ Open::Started) => open,
            (class::ZWJ, Open::Started) => Open::Joined,
            _ if next.is_pictographic() => Open::Started,
            _ => Open::Nothing,
        };
        self.odd_flag = class == class::REGIONAL_INDICATOR && !self.odd_flag;
        breaks
    }

    fn breaks(&self, last: u32, next: Properties) -> bool {
        use class::{CONTROL, CR, L, LF, LV, LVT, PREPEND, REGIONAL_INDICATOR, SPACING_MARK, T, V, ZWJ};
        match (last, next.grapheme()) {
            (CR, LF) => false,
            (CR | LF | CONTROL, _) | (_, CR | LF | CONTROL) => true,
            (L, L | V | LV | LVT)
            | (LV | V, V | T)
            | (LVT | T, T)
            | (_, class::EXTEND | ZWJ | SPACING_MARK)
            | (PREPEND, _) => false,
            _ if self.conjunct == Open::Joined && next.conjunct() == CONSONANT => false,
            _ if self.pictograph == Open::Joined && next.is_pictographic() => false,
            (REGIONAL_INDICATOR, REGIONAL_INDICATOR) => !self.odd_flag,
            _ => true,
        }
    }
}
