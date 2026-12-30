//! gb18030, which decodes GBK too, Big5 and EUC-KR. No byte of ASCII comes first here: those are written at once.

use super::Step;
use super::indexes::{BIG5, EUC_KR, GB18030, big5_plane, gb18030_range};

const LEADS: std::ops::RangeInclusive<u8> = 0x81..=0xFE;

/// The character of a lead byte and the next, or why there is none: a byte of ASCII after a lead one that is wrong is
/// read again.
pub fn pair_or_invalid(found: Option<char>, second: u8) -> Step {
    match found {
        Some(found) => Step::One(found, 2),
        None => Step::Invalid(if second.is_ascii() { 1 } else { 2 }),
    }
}

pub fn gb18030(rest: &[u8]) -> Step {
    let first = rest[0];
    if first == 0x80 {
        return Step::One('€', 1);
    }
    if !LEADS.contains(&first) {
        return Step::Invalid(1);
    }
    let Some(&second) = rest.get(1) else { return Step::Incomplete };
    if second.is_ascii_digit() {
        return four_bytes(rest, first, second);
    }
    let offset = if second < 0x7F { 0x40 } else { 0x41 };
    let is_trail = matches!(second, 0x40..=0x7E | 0x80..=0xFE);
    let pointer = is_trail.then(|| usize::from(first - 0x81) * 190 + usize::from(second - offset));
    pair_or_invalid(pointer.and_then(|pointer| GB18030.get(pointer)), second)
}

/// A character of gb18030 with a digit in its second byte and in its fourth.
fn four_bytes(rest: &[u8], first: u8, second: u8) -> Step {
    let Some(&third) = rest.get(2) else { return Step::Incomplete };
    if !LEADS.contains(&third) {
        return Step::Invalid(1);
    }
    let Some(&fourth) = rest.get(3) else { return Step::Incomplete };
    if !fourth.is_ascii_digit() {
        return Step::Invalid(1);
    }
    let high = u32::from(first - 0x81) * 12600 + u32::from(second - b'0') * 1260;
    let pointer = high + u32::from(third - 0x81) * 10 + u32::from(fourth - b'0');
    gb18030_range(pointer).map_or(Step::Invalid(4), |found| Step::One(found, 4))
}

pub fn big5(rest: &[u8]) -> Step {
    let first = rest[0];
    if !LEADS.contains(&first) {
        return Step::Invalid(1);
    }
    let Some(&second) = rest.get(1) else { return Step::Incomplete };
    if !matches!(second, 0x40..=0x7E | 0xA1..=0xFE) {
        return pair_or_invalid(None, second);
    }
    let offset = if second < 0x7F { 0x40 } else { 0x62 };
    let pointer = usize::from(first - 0x81) * 157 + usize::from(second - offset);
    match pointer {
        1133 => Step::Two(['\u{ca}', '\u{304}'], 2),
        1135 => Step::Two(['\u{ca}', '\u{30c}'], 2),
        1164 => Step::Two(['\u{ea}', '\u{304}'], 2),
        1166 => Step::Two(['\u{ea}', '\u{30c}'], 2),
        _ => {
            let point = BIG5.point(pointer).map(|point| big5_plane(pointer) + point);
            pair_or_invalid(point.and_then(char::from_u32), second)
        }
    }
}

pub fn euc_kr(rest: &[u8]) -> Step {
    let first = rest[0];
    if !LEADS.contains(&first) {
        return Step::Invalid(1);
    }
    let Some(&second) = rest.get(1) else { return Step::Incomplete };
    let is_trail = (0x41..=0xFE).contains(&second);
    let pointer = is_trail.then(|| usize::from(first - 0x81) * 190 + usize::from(second - 0x41));
    pair_or_invalid(pointer.and_then(|pointer| EUC_KR.get(pointer)), second)
}
