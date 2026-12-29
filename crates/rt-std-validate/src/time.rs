//! The `date-time` of RFC 3339.

const MINUTES_OF_DAY: i32 = 24 * 60;
/// The minute of the day, in UTC, that a leap second ends.
const LEAP_MINUTE: i32 = MINUTES_OF_DAY - 1;

/// Whether `text` is a date with its time and its offset as RFC 3339 writes them.
#[must_use]
pub fn is_date_time(text: &[u8]) -> bool {
    parsed(text).is_some()
}

fn parsed(text: &[u8]) -> Option<()> {
    let mut rest = text;
    let year = digits(&mut rest, 4)?;
    let month = after(&mut rest, b"-", 1..=12)?;
    after(&mut rest, b"-", 1..=days_of(year, month))?;
    let hour = after(&mut rest, b"Tt", 0..=23)?;
    let minute = after(&mut rest, b":", 0..=59)?;
    let second = after(&mut rest, b":", 0..=60)?;
    if let Some(fraction) = rest.strip_prefix(b".") {
        let size = fraction.iter().take_while(|byte| byte.is_ascii_digit()).count();
        rest = fraction.get(size..).filter(|_| size > 0)?;
    }
    let offset = offset(rest)?;
    let in_utc = (hour * 60 + minute - offset).rem_euclid(MINUTES_OF_DAY);
    (second < 60 || in_utc == LEAP_MINUTE).then_some(())
}

/// The minutes that `text`, all of it, says the time is ahead of UTC.
fn offset(text: &[u8]) -> Option<i32> {
    if matches!(text, b"Z" | b"z") {
        return Some(0);
    }
    let sign = if text.first() == Some(&b'-') { -1 } else { 1 };
    let mut rest = text;
    let hours = after(&mut rest, b"+-", 0..=23)?;
    let minutes = after(&mut rest, b":", 0..=59)?;
    rest.is_empty().then_some(sign * (hours * 60 + minutes))
}

/// The number of two digits after one of the characters `before`, when it is in the range.
fn after(rest: &mut &[u8], before: &[u8], range: std::ops::RangeInclusive<i32>) -> Option<i32> {
    let (first, tail) = rest.split_first()?;
    if !before.contains(first) {
        return None;
    }
    *rest = tail;
    digits(rest, 2).filter(|number| range.contains(number))
}

fn digits(rest: &mut &[u8], count: usize) -> Option<i32> {
    let (number, tail) = rest.split_at_checked(count)?;
    *rest = tail;
    number.iter().try_fold(0, |sum, byte| byte.is_ascii_digit().then(|| sum * 10 + i32::from(byte - b'0')))
}

fn days_of(year: i32, month: i32) -> i32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}
