//! The texts of a duration (028 FR-006): `1h30m`, `250ms`, `1.5h`, and those of ISO 8601, `PT1H30M`. The compiler reads
//! the literals with the same function.

/// Why a text is no duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DurationError {
    /// It is not written as one.
    Syntax,
    /// Its nanoseconds do not fit in 64 bits.
    Range,
}

const SECOND: i128 = 1_000_000_000;
const MINUTE: i128 = 60 * SECOND;
const HOUR: i128 = 60 * MINUTE;
const DAY: i128 = 24 * HOUR;
/// The most nanoseconds, on both sides of 0. What is left of an `i64` says that a text is wrong.
const MOST: i128 = 9_223_372_036_854_775_806;
/// The most digits of a number; longer ones say nothing more.
const MOST_DIGITS: usize = 18;
/// The units of the short form, each after the ones that it may follow.
const SHORT: [(&str, i128); 8] = [
    ("d", DAY),
    ("h", HOUR),
    ("ms", 1_000_000),
    ("m", MINUTE),
    ("s", SECOND),
    ("us", 1000),
    ("\u{b5}s", 1000),
    ("ns", 1),
];
const ISO_DATE: [(&str, i128); 2] = [("W", 7 * DAY), ("D", DAY)];
const ISO_TIME: [(&str, i128); 3] = [("H", HOUR), ("M", MINUTE), ("S", SECOND)];

/// The nanoseconds of a duration.
///
/// ```
/// use rt_std_time::duration::parse;
/// assert_eq!(parse("1h30m"), Ok(5_400_000_000_000));
/// assert_eq!(parse("PT0.5S"), Ok(500_000_000));
/// ```
///
/// # Errors
///
/// When `text` is not written as a duration, or its nanoseconds do not fit in 64 bits.
pub fn parse(text: &str) -> Result<i64, DurationError> {
    let (sign, rest) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let nanos = match rest.strip_prefix('P') {
        Some(iso) => of_iso(iso),
        None => of_parts(rest, &SHORT).map(|(nanos, _)| nanos),
    };
    let nanos = nanos.ok_or(DurationError::Syntax)?;
    if nanos > MOST {
        return Err(DurationError::Range);
    }
    i64::try_from(sign * nanos).map_err(|_| DurationError::Range)
}

fn of_iso(text: &str) -> Option<i128> {
    let (date, time) = match text.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let (days, is_exact) = if date.is_empty() && time.is_some() { (0, true) } else { of_parts(date, &ISO_DATE)? };
    let Some(time) = time else { return Some(days) };
    // Only the last number may have a fraction.
    let (rest, _) = of_parts(time, &ISO_TIME).filter(|_| is_exact)?;
    Some(days + rest)
}

/// The sum of numbers with their units, each unit smaller than the one before, and whether the last number is whole.
/// None for a text that is not that, or with a fraction before its last number.
fn of_parts(text: &str, units: &[(&str, i128)]) -> Option<(i128, bool)> {
    let mut rest = text;
    let mut total = 0;
    let mut last = i128::MAX;
    let mut is_whole = true;
    while !rest.is_empty() {
        let (whole, after) = digits(rest)?;
        let (fraction, after) = match after.strip_prefix(['.', ',']) {
            Some(after) => digits(after).map(|(fraction, after)| (Some(fraction), after))?,
            None => (None, after),
        };
        let (name, unit) = *units.iter().find(|(name, _)| after.starts_with(name))?;
        if unit >= last || !is_whole {
            return None;
        }
        total += number(whole) * unit + fraction.map_or(0, |digits| part(digits, unit));
        (rest, last, is_whole) = (&after[name.len()..], unit, fraction.is_none());
    }
    (last != i128::MAX).then_some((total, is_whole))
}

/// The digits that a text starts with, from one to [`MOST_DIGITS`], and what follows them.
fn digits(text: &str) -> Option<(&str, &str)> {
    let end = text.bytes().take_while(u8::is_ascii_digit).count();
    (1..=MOST_DIGITS).contains(&end).then(|| text.split_at(end))
}

fn number(digits: &str) -> i128 {
    digits.bytes().fold(0, |number, digit| number * 10 + i128::from(digit - b'0'))
}

/// The nanoseconds of the decimals `digits` of a unit, without what is less than one.
fn part(digits: &str, unit: i128) -> i128 {
    let scale = digits.bytes().fold(1, |scale, _| scale * 10);
    number(digits) * unit / scale
}
