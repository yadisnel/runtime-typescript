//! The encodings that need no table: UTF-8, UTF-16 and `x-user-defined`.

use super::Step;

/// `rest` does not start with a character: those are written at once.
pub fn utf8(rest: &[u8]) -> Step {
    let error = str::from_utf8(rest).err().and_then(|error| error.error_len());
    error.map_or(Step::Incomplete, Step::Invalid)
}

/// `unit` reads two bytes in the order of the encoding.
pub fn utf16(rest: &[u8], unit: fn([u8; 2]) -> u16) -> Step {
    let unit_at = |at: usize| rest.get(at..at + 2).map(|pair| unit([pair[0], pair[1]]));
    let Some(first) = unit_at(0) else { return Step::Incomplete };
    if let Some(found) = char::from_u32(u32::from(first)) {
        return Step::One(found, 2);
    }
    if first >= 0xDC00 {
        return Step::Invalid(2);
    }
    let Some(second) = unit_at(2) else { return Step::Incomplete };
    match char::decode_utf16([first, second]).next() {
        Some(Ok(found)) => Step::One(found, 4),
        // The second unit starts another character.
        _ => Step::Invalid(2),
    }
}

/// `byte`, from 0x80 up, is a character of private use.
pub fn user_defined(byte: u8) -> Step {
    char::from_u32(0xF700 + u32::from(byte)).map_or(Step::Invalid(1), |found| Step::One(found, 1))
}
