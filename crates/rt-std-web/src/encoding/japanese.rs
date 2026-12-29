//! EUC-JP, `Shift_JIS` and ISO-2022-JP. No byte of ASCII comes first in the first two: those are written at once.

use super::Step;
use super::indexes::{JIS0208, JIS0212};
use super::multi_byte::pair_or_invalid;

pub const ESCAPE: u8 = 0x1B;
/// The first character of the half-width katakana.
const KATAKANA: u32 = 0xFF61;
/// The pointers of `Shift_JIS` that are of private use, from U+E000 on.
const PRIVATE: std::ops::RangeInclusive<usize> = 8836..=10715;

/// How ISO-2022-JP reads what comes, which its escape sequences say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    #[default]
    Ascii,
    Roman,
    Katakana,
    /// Two bytes for each character.
    Double,
}

impl Mode {
    pub const fn of(number: u8) -> Self {
        match number {
            1 => Self::Roman,
            2 => Self::Katakana,
            3 => Self::Double,
            _ => Self::Ascii,
        }
    }
}

fn katakana(offset: u8, taken: usize) -> Step {
    char::from_u32(KATAKANA + u32::from(offset)).map_or(Step::Invalid(taken), |found| Step::One(found, taken))
}

/// The pointer of two bytes that go from `base` up.
fn pointer(base: u8, first: u8, second: u8) -> usize {
    usize::from(first - base) * 94 + usize::from(second - base)
}

pub fn euc_jp(rest: &[u8]) -> Step {
    let first = rest[0];
    if !matches!(first, 0x8E | 0x8F | 0xA1..=0xFE) {
        return Step::Invalid(1);
    }
    let Some(&second) = rest.get(1) else { return Step::Incomplete };
    match (first, second) {
        (0x8E, 0xA1..=0xDF) => katakana(second - 0xA1, 2),
        (0x8F, 0xA1..=0xFE) => match rest.get(2) {
            None => Step::Incomplete,
            Some(&third) => {
                let is_trail = (0xA1..=0xFE).contains(&third);
                let found = if is_trail { JIS0212.get(pointer(0xA1, second, third)) } else { None };
                let wrong = Step::Invalid(if third.is_ascii() { 2 } else { 3 });
                found.map_or(wrong, |found| Step::One(found, 3))
            }
        },
        (0xA1..=0xFE, 0xA1..=0xFE) => pair_or_invalid(JIS0208.get(pointer(0xA1, first, second)), second),
        _ => pair_or_invalid(None, second),
    }
}

pub fn shift_jis(rest: &[u8]) -> Step {
    let first = rest[0];
    match first {
        0x80 => return Step::One('\u{80}', 1),
        0xA1..=0xDF => return katakana(first - 0xA1, 1),
        0x81..=0x9F | 0xE0..=0xFC => {}
        _ => return Step::Invalid(1),
    }
    let Some(&second) = rest.get(1) else { return Step::Incomplete };
    if !matches!(second, 0x40..=0x7E | 0x80..=0xFC) {
        return pair_or_invalid(None, second);
    }
    let offset = if second < 0x7F { 0x40 } else { 0x41 };
    let base = if first < 0xA0 { 0x81 } else { 0xC1 };
    let pointer = usize::from(first - base) * 188 + usize::from(second - offset);
    let found = if PRIVATE.contains(&pointer) {
        u32::try_from(pointer - PRIVATE.start()).ok().and_then(|place| char::from_u32(0xE000 + place))
    } else {
        JIS0208.get(pointer)
    };
    pair_or_invalid(found, second)
}

/// `is_after_escape` says that the last thing read was an escape sequence: another one then is an error.
pub fn iso_2022_jp(mode: &mut Mode, is_after_escape: &mut bool, rest: &[u8]) -> Step {
    let first = rest[0];
    if first == ESCAPE {
        return escape(mode, is_after_escape, rest);
    }
    *is_after_escape = false;
    match (*mode, first) {
        (Mode::Roman, 0x5C) => Step::One('¥', 1),
        (Mode::Roman, 0x7E) => Step::One('\u{203e}', 1),
        (Mode::Ascii | Mode::Roman, 0..=0x7F) if !matches!(first, 0x0E | 0x0F) => Step::One(char::from(first), 1),
        (Mode::Katakana, 0x21..=0x5F) => katakana(first - 0x21, 1),
        (Mode::Double, 0x21..=0x7E) => match rest.get(1) {
            None => Step::Incomplete,
            Some(&second @ 0x21..=0x7E) => {
                JIS0208.get(pointer(0x21, first, second)).map_or(Step::Invalid(2), |found| Step::One(found, 2))
            }
            Some(&ESCAPE) => Step::Invalid(1),
            Some(_) => Step::Invalid(2),
        },
        _ => Step::Invalid(1),
    }
}

fn escape(mode: &mut Mode, is_after_escape: &mut bool, rest: &[u8]) -> Step {
    *mode = match rest {
        [_, b'(', b'B', ..] => Mode::Ascii,
        [_, b'(', b'J', ..] => Mode::Roman,
        [_, b'(', b'I', ..] => Mode::Katakana,
        [_, b'$', b'@' | b'B', ..] => Mode::Double,
        [_] | [_, b'(' | b'$'] => return Step::Incomplete,
        _ => {
            *is_after_escape = false;
            return Step::Invalid(1);
        }
    };
    if std::mem::replace(is_after_escape, true) { Step::Invalid(3) } else { Step::Nothing(3) }
}
