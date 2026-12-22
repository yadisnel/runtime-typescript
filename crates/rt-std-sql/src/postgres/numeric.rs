//! `numeric` in its binary format: groups of four digits, where the first one is of the weight that goes with it.

const POSITIVE: u16 = 0;
const NEGATIVE: u16 = 0x4000;
const NAN: u16 = 0xC000;
const INFINITY: u16 = 0xD000;
const NEGATIVE_INFINITY: u16 = 0xF000;
/// The most digits that PostgreSQL has before the point and after it.
const MOST_WHOLE: usize = 131_072;
const MOST_DECIMALS: usize = 16_383;

/// The bytes of a number that a person writes, or `None` when it is not one.
pub fn encode(text: &str) -> Option<Vec<u8>> {
    let special = match text {
        "NaN" => Some(NAN),
        "Infinity" => Some(INFINITY),
        "-Infinity" => Some(NEGATIVE_INFINITY),
        _ => None,
    };
    if let Some(sign) = special {
        return Some(write(&[], 0, sign, 0));
    }
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (NEGATIVE, digits),
        None => (POSITIVE, text.strip_prefix('+').unwrap_or(text)),
    };
    let (digits, exponent) = match digits.split_once(['e', 'E']) {
        Some((digits, exponent)) => (digits, exponent.parse::<i32>().ok()?),
        None => (digits, 0),
    };
    let (whole, decimals) = digits.split_once('.').unwrap_or((digits, ""));
    let is_right = !(whole.is_empty() && decimals.is_empty())
        && (whole.to_owned() + decimals).bytes().all(|byte| byte.is_ascii_digit());
    if !is_right || exponent.unsigned_abs() as usize > MOST_WHOLE {
        return None;
    }
    let (whole, decimals) = shift(whole, decimals, exponent);
    let whole = whole.trim_start_matches('0');
    if whole.len() > MOST_WHOLE || decimals.len() > MOST_DECIMALS {
        return None;
    }
    let scale = u16::try_from(decimals.len()).ok()?;
    // Both sides go in whole groups from the point.
    let before = "0".repeat((4 - whole.len() % 4) % 4) + whole;
    let after = decimals.clone() + &"0".repeat((4 - decimals.len() % 4) % 4);
    let mut groups: Vec<u16> = Vec::new();
    for group in (before.clone() + &after).as_bytes().chunks(4) {
        groups.push(group.iter().fold(0, |value, digit| value * 10 + u16::from(digit - b'0')));
    }
    let zeros = groups.iter().take_while(|group| **group == 0).count();
    let weight = i32::try_from(before.len() / 4).ok()? - 1 - i32::try_from(zeros).ok()?;
    groups.drain(..zeros);
    while groups.last() == Some(&0) {
        groups.pop();
    }
    if groups.is_empty() {
        return Some(write(&[], 0, POSITIVE, scale));
    }
    Some(write(&groups, i16::try_from(weight).ok()?, sign, scale))
}

/// The digits of both sides of the point after it moves.
fn shift(whole: &str, decimals: &str, exponent: i32) -> (String, String) {
    let places = exponent.unsigned_abs() as usize;
    if exponent >= 0 {
        let moved = places.min(decimals.len());
        (format!("{whole}{}{}", &decimals[..moved], "0".repeat(places - moved)), decimals[moved..].to_owned())
    } else {
        let moved = places.min(whole.len());
        let at = whole.len() - moved;
        (whole[..at].to_owned(), format!("{}{}{decimals}", "0".repeat(places - moved), &whole[at..]))
    }
}

fn write(groups: &[u16], weight: i16, sign: u16, scale: u16) -> Vec<u8> {
    let count = u16::try_from(groups.len()).unwrap_or(u16::MAX);
    let mut out = Vec::with_capacity(8 + groups.len() * 2);
    for part in [count.to_be_bytes(), weight.to_be_bytes(), sign.to_be_bytes(), scale.to_be_bytes()] {
        out.extend_from_slice(&part);
    }
    out.extend(groups.iter().flat_map(|group| group.to_be_bytes()));
    out
}

fn digits(groups: impl Iterator<Item = u16>) -> String {
    let mut out = String::new();
    for group in groups {
        for place in [1000, 100, 10, 1] {
            out.extend(char::from_digit(u32::from(group / place % 10), 10));
        }
    }
    out
}

/// The number as a person writes it, or `None` for bytes that are not one.
pub fn decode(bytes: &[u8]) -> Option<String> {
    let (head, groups) = bytes.split_first_chunk::<8>()?;
    let part = |at: usize| u16::from_be_bytes([head[at], head[at + 1]]);
    let (count, sign, scale) = (usize::from(part(0)), part(4), usize::from(part(6)));
    let weight = i32::from(part(2).cast_signed());
    if groups.len() != count * 2 || scale > MOST_DECIMALS {
        return None;
    }
    let prefix = match sign {
        POSITIVE => "",
        NEGATIVE => "-",
        NAN => return Some("NaN".to_owned()),
        INFINITY => return Some("Infinity".to_owned()),
        NEGATIVE_INFINITY => return Some("-Infinity".to_owned()),
        _ => return None,
    };
    let groups: Vec<u16> = groups.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
    if groups.iter().any(|group| *group > 9999) {
        return None;
    }
    // The group of a weight, which is zero where the bytes have none.
    let group = |at: i32| usize::try_from(weight - at).ok().and_then(|place| groups.get(place)).copied().unwrap_or(0);
    let mut out = prefix.to_owned();
    let whole = digits((0..=weight.max(0)).rev().map(group));
    let whole = whole.trim_start_matches('0');
    out.push_str(if whole.is_empty() { "0" } else { whole });
    if scale > 0 {
        let last = i32::try_from(scale.div_ceil(4)).ok()?;
        let decimals = digits((1..=last).map(|at| group(-at)));
        out.push('.');
        out.push_str(&decimals[..scale]);
    }
    Some(out)
}
