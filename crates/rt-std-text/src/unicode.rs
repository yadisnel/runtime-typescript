//! The functions over the segments, the width and the case of a text, which is WTF-8 as the strings of 004.

pub use rt_cldr::Granularity;
use rt_cldr::case::{self, Language};
use rt_cldr::{breaks, combining_class};
use rt_std_lang::wtf8::{code_points, from_points, places};

/// The graphemes, the words with what is between them, or the sentences of `text`.
///
/// ```
/// use rt_std_text::unicode::{Granularity, segments};
///
/// assert_eq!(segments("un día".as_bytes(), Granularity::Word), [&b"un"[..], b" ", "día".as_bytes()]);
/// ```
#[must_use]
pub fn segments(text: &[u8], granularity: Granularity) -> Vec<&[u8]> {
    let mut start = 0;
    let ends = breaks(granularity, places(text), text.len());
    ends.map(|end| &text[std::mem::replace(&mut start, end)..end]).collect()
}

/// How many graphemes `text` has.
///
/// ```
/// assert_eq!(rt_std_text::unicode::graphemes("e\u{301}a".as_bytes()), 2);
/// ```
#[must_use]
pub fn graphemes(text: &[u8]) -> usize {
    if text.iter().all(|byte| matches!(byte, b' '..=b'~')) {
        return text.len();
    }
    breaks(Granularity::Grapheme, places(text), text.len()).count()
}

/// Whether `segment`, one of those of [`Granularity::Word`], is a word and not what is between two.
#[must_use]
pub fn is_word(segment: &[u8]) -> bool {
    rt_cldr::is_word(code_points(segment))
}

/// How many cells of a terminal `text` takes.
#[must_use]
pub fn width(text: &[u8]) -> usize {
    if text.iter().all(|byte| matches!(byte, b' '..=b'~')) {
        return text.len();
    }
    segments(text, Granularity::Grapheme).into_iter().map(|grapheme| rt_cldr::width(code_points(grapheme))).sum()
}

/// The full case folding of `text`.
#[must_use]
pub fn fold(text: &[u8]) -> Vec<u8> {
    from_points(case::fold(code_points(text)), text.len())
}

/// `word` with its first letter in title case and the rest in lower case, by the rules of the locale `tag`.
#[must_use]
pub fn title(word: &[u8], tag: &str) -> Vec<u8> {
    let points: Vec<u32> = code_points(word).collect();
    from_points(case::title(Language::of(tag), &points), word.len())
}

/// What a code point is in a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Class {
    /// What no word has.
    Other = 0,
    /// A letter in lower case, or without case.
    Letter = 1,
    /// A letter in upper case or in title case.
    Capital = 2,
    /// A number.
    Number = 3,
    /// A mark, which goes with the letter before.
    Mark = 4,
}

/// The class of `point`.
#[must_use]
pub fn class(point: u32) -> Class {
    let Some(c) = char::from_u32(point) else { return Class::Other };
    if combining_class(point) != 0 {
        Class::Mark
    } else if c.is_numeric() {
        Class::Number
    } else if !c.is_alphabetic() {
        Class::Other
    } else if c.is_lowercase() || c.to_lowercase().eq([c]) {
        Class::Letter
    } else {
        Class::Capital
    }
}
