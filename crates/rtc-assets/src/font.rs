//! The font of an import (045 FR-006): cut to the characters of the project, and packed as WOFF2.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use rt_font::{Font, FontError};

/// The characters of `[build.fonts] keep` when the project does not say them: those of a keyboard in English, for what
/// a page shows that is not written in the program.
const KEPT: RangeInclusive<char> = ' '..='~';

/// The font as the program serves it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFile {
    /// Its family, or nothing when the font has no name.
    pub family: Option<String>,
    /// The file, in WOFF2.
    pub bytes: Vec<u8>,
}

/// The characters that the fonts of a project keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Characters(BTreeSet<char>);

impl Characters {
    /// Those of the texts of the program, in upper and lower case because a style sheet may change it, and those of
    /// `keep`.
    pub fn of<'a>(texts: impl Iterator<Item = &'a str>, keep: Option<&[RangeInclusive<char>]>) -> Self {
        let mut characters: BTreeSet<char> = keep.unwrap_or(&[KEPT]).iter().cloned().flatten().collect();
        for character in texts.flat_map(str::chars) {
            characters.extend(character.to_uppercase().chain(character.to_lowercase()).chain([character]));
        }
        Self(characters)
    }
}

/// The family of a font, or nothing when the font has no name.
///
/// # Errors
///
/// What is wrong with the font.
pub fn family(bytes: &[u8]) -> Result<Option<String>, FontError> {
    Ok(Font::read(bytes)?.family())
}

/// Makes the file of a font from the one of the project.
///
/// # Errors
///
/// What is wrong with the font.
pub fn font(bytes: &[u8], characters: &Characters) -> Result<FontFile, FontError> {
    let font = Font::read(bytes)?;
    Ok(FontFile { family: font.family(), bytes: font.subset(&characters.0)?.woff2() })
}
