//! The dates of HTTP (RFC 9110, section 5.6.7), as seconds from 1970 in UTC.

use rt_x509::time::{civil_from_days, days_from_civil};

const DAY: i64 = 86_400;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// 1970 began on a Thursday.
const WEEK: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
/// A year of two digits this many years ahead is of the century before.
const AHEAD: i64 = 50;

/// `time` as a server writes it: `Sun, 06 Nov 1994 08:49:37 GMT`.
#[must_use]
pub fn written(time: i64) -> String {
    let (days, rest) = (time.div_euclid(DAY), time.rem_euclid(DAY));
    let (year, month, day) = civil_from_days(days);
    let name = |names: &[&'static str], at: i64| usize::try_from(at).ok().and_then(|at| names.get(at)).copied();
    let week = name(&WEEK, days.rem_euclid(7)).unwrap_or_default();
    let month = name(&MONTHS, month - 1).unwrap_or_default();
    let (hour, minute, second) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{week}, {day:02} {month} {year:04} {hour:02}:{minute:02}:{second:02} GMT")
}

/// The time of `text`, in the form of [`written`] or in one of the two old ones that a client may still send:
/// `Sunday, 06-Nov-94 08:49:37 GMT` and `Sun Nov  6 08:49:37 1994`. The year of `now` says the century of the first.
#[must_use]
pub fn read(text: &str, now: i64) -> Option<i64> {
    let parts: Vec<&str> = text.split([' ', '-']).filter(|part| !part.is_empty()).collect();
    let (year, month, day, time) = match parts.as_slice() {
        [_, day, month, year, time, "GMT"] if year.len() == 2 => (near(number(year, 0..=99)?, now), month, day, time),
        [_, day, month, year, time, "GMT"] | [_, month, day, time, year] => (number(year, 1..=9999)?, month, day, time),
        _ => return None,
    };
    let month = i64::try_from(MONTHS.iter().position(|name| name == month)?).ok()? + 1;
    let days = days_from_civil(year, month, number(day, 1..=31)?);
    let mut clock = time.split(':');
    // A minute may have a second more.
    let mut next = |most| number(clock.next()?, 0..=most);
    let seconds = next(23)? * 3600 + next(59)? * 60 + next(60)?;
    (clock.next().is_none() && civil_from_days(days).1 == month).then_some(days * DAY + seconds)
}

/// The year that ends in `short` and is at most [`AHEAD`] years after `now`.
fn near(short: i64, now: i64) -> i64 {
    let last = civil_from_days(now.div_euclid(DAY)).0 + AHEAD;
    last - (last - short).rem_euclid(100)
}

fn number(text: &str, right: std::ops::RangeInclusive<i64>) -> Option<i64> {
    let is_digits = text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|number| is_digits && right.contains(number))
}
