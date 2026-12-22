//! The properties of a code point that break text, measure it and change its case, packed in 32 bits by `rt-cldrgen`.

use crate::tables::{PROPERTIES, PROPERTIES_OF_BLOCKS, PROPERTIES_OF_INDEX};

/// The place of `cp` in the blocks of a table of two steps, whose last block is of every code point after the index.
pub(crate) fn place(index: &[u16], cp: u32) -> usize {
    let block = index.get(cp as usize >> 6).or(index.last()).copied().unwrap_or_default();
    (usize::from(block) << 6) | (cp as usize & 0x3F)
}

/// The properties of a code point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Properties(u32);

impl Properties {
    /// The properties of `cp`, a lone surrogate included.
    pub(crate) fn of(cp: u32) -> Properties {
        let set = PROPERTIES_OF_BLOCKS.get(place(&PROPERTIES_OF_INDEX, cp)).copied().unwrap_or_default();
        Properties(PROPERTIES[usize::from(set)])
    }

    /// `Grapheme_Cluster_Break`, as the constants of `graphemes.rs`.
    pub(crate) fn grapheme(self) -> u32 {
        self.0 & 0xF
    }

    /// `Indic_Conjunct_Break`: 0 for `None`, then `Consonant`, `Linker` and `Extend`.
    pub(crate) fn conjunct(self) -> u32 {
        self.0 >> 4 & 3
    }

    /// `Extended_Pictographic`.
    pub(crate) fn is_pictographic(self) -> bool {
        self.0 >> 6 & 1 == 1
    }

    /// `Word_Break`, as the constants of `words.rs`.
    pub(crate) fn word(self) -> u32 {
        self.0 >> 8 & 0x1F
    }

    /// `Sentence_Break`, as the constants of `sentences.rs`.
    pub(crate) fn sentence(self) -> u32 {
        self.0 >> 16 & 0xF
    }

    /// How many cells of a terminal it takes: 0 for marks, controls and what joins the letter before, 2 for the wide
    /// ones of East Asia and for emoji.
    pub(crate) fn width(self) -> usize {
        match self.0 >> 24 & 3 {
            0 => 1,
            1 => 0,
            _ => 2,
        }
    }

    /// `Cased`.
    pub(crate) fn is_cased(self) -> bool {
        self.0 >> 26 & 1 == 1
    }

    /// `Case_Ignorable`.
    pub(crate) fn is_case_ignorable(self) -> bool {
        self.0 >> 27 & 1 == 1
    }

    /// `Soft_Dotted`: a letter whose dot a mark above replaces.
    pub(crate) fn is_soft_dotted(self) -> bool {
        self.0 >> 28 & 1 == 1
    }
}

/// How many cells of a terminal a grapheme takes (UAX #11): those of its first code point that takes any, and two for
/// a pictograph that asks for its emoji form.
#[must_use]
pub fn width(grapheme: impl IntoIterator<Item = u32>) -> usize {
    const EMOJI_FORM: u32 = 0xFE0F;
    let mut width = 0;
    let mut pictograph = false;
    for cp in grapheme {
        let properties = Properties::of(cp);
        if width == 0 {
            width = properties.width();
            pictograph = properties.is_pictographic();
        } else if cp == EMOJI_FORM && pictograph {
            return 2;
        }
    }
    width
}
