//! Fonts (045 FR-006): the files that hold them, and a font cut to the characters that a project shows (D-086).
//!
//! A cut font keeps the numbers of its glyphs, so the tables with its ligatures and its kerning stay as they are. The
//! glyphs that no text can reach lose their outlines.

#![forbid(unsafe_code)]

mod cff;
mod charstring;
mod closure;
mod cmap;
mod colors;
mod data;
mod face;
mod glyf;
mod layout;
mod name;
mod sfnt;
mod subset;
mod variation;
mod woff;
mod woff2;
mod woff2_glyf;

use std::fmt;

pub use sfnt::Font;

/// What is wrong with the file of a font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontError {
    /// Its first bytes are not those of a font.
    NotAFont,
    /// It has several fonts, which browsers do not read.
    Collection,
    /// This part of the file is missing or cut short.
    Broken([u8; 4]),
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAFont => f.write_str("the file is not a TrueType, OpenType, WOFF or WOFF2 font"),
            Self::Collection => f.write_str("the file is a collection of fonts, and a page needs one font"),
            Self::Broken(part) => write!(f, "the part `{}` of the font is missing or broken", part.escape_ascii()),
        }
    }
}

impl std::error::Error for FontError {}
