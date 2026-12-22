//! Cron schedules of five fields (minute, hour, day of the month, month and day of the week) and the next run after an
//! instant in a time zone of [`rt_tz`], read on its local clock.
//!
//! Each field takes `*`, a number, a range `a-b`, a step `*/n`, `a/n` or `a-b/n`, and lists of those separated by
//! commas. Months and days of the week also take their English names (`JAN`, `MON`), and Sunday is `0` or `7`. As in
//! cron, when both the day of the month and the day of the week are restricted a day that matches either runs. The
//! shortcuts `@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight` and `@hourly` stand for their
//! schedules.
//!
//! When the clock changes, a schedule that names its hours runs once for each time it names: a time that the clock
//! jumps over runs at the first instant after the jump, and one that happens twice runs the first time. A schedule for
//! every hour follows the elapsed time, so `*/15 * * * *` runs every fifteen minutes that night too.
//!
//! ```
//! use rt_cron::Schedule;
//! use rt_tz::Zone;
//!
//! let nightly = Schedule::parse("0 3 * * *")?;
//! let madrid = Zone::named("Europe/Madrid").ok_or("no zone")?;
//! // After 2026-11-24 00:00 UTC it runs at 03:00 in Madrid, 02:00 UTC.
//! assert_eq!(nightly.next_after(&madrid, 1_795_478_400), Some(1_795_485_600));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![forbid(unsafe_code)]

use rt_tz::Zone;

const MINUTE: i64 = 60;
const HOUR: i64 = 3_600;
const DAY: i64 = 86_400;
/// How far the next run is looked for: the calendar repeats after 400 years, days of the week included, so a schedule
/// that does not run in them never runs.
const HORIZON: i64 = 146_097 * DAY;
/// The farthest instant from the epoch that is looked at: the 100,000,000 days of ECMAScript.
const MAX_INSTANT: i64 = 100_000_000 * DAY;
/// The bits of the 24 hours of a day.
const EVERY_HOUR: u64 = (1 << 24) - 1;

const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
const WEEKDAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

/// Why a schedule does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CronError {
    /// It does not have five fields.
    Fields(usize),
    /// A field has a value it does not take.
    Value {
        /// The field.
        field: &'static str,
        /// What it has.
        value: String,
    },
}

impl std::fmt::Display for CronError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fields(count) => write!(f, "a cron schedule has five fields, not {count}"),
            Self::Value { field, value } => write!(f, "the {field} field does not take {value:?}"),
        }
    }
}

impl std::error::Error for CronError {}

/// The number in `raw`, which only has digits.
fn digits(raw: &str) -> Option<u32> {
    raw.bytes().all(|b| b.is_ascii_digit()).then(|| raw.parse().ok())?
}

/// One field: its name, its bounds and the names of its values.
struct Field {
    name: &'static str,
    min: u32,
    max: u32,
    names: &'static [&'static str],
    /// The value of the first name: 1 for the months, 0 for the days of the week.
    first: u32,
}

const FIELDS: [Field; 5] = [
    Field { name: "minute", min: 0, max: 59, names: &[], first: 0 },
    Field { name: "hour", min: 0, max: 23, names: &[], first: 0 },
    Field { name: "day of the month", min: 1, max: 31, names: &[], first: 0 },
    Field { name: "month", min: 1, max: 12, names: &MONTHS, first: 1 },
    Field { name: "day of the week", min: 0, max: 7, names: &WEEKDAYS, first: 0 },
];

impl Field {
    fn error(&self, value: &str) -> CronError {
        CronError::Value { field: self.name, value: value.to_owned() }
    }

    fn number(&self, raw: &str) -> Result<u32, CronError> {
        let upper = raw.to_ascii_uppercase();
        let named = (self.first..).zip(self.names).find(|(_, n)| **n == upper);
        let value = match named {
            Some((value, _)) => value,
            None => digits(raw).ok_or_else(|| self.error(raw))?,
        };
        if value < self.min || value > self.max {
            return Err(self.error(raw));
        }
        Ok(value)
    }

    /// The values of one element of a list: `*`, `a` or `a-b`, with an optional step `/n`.
    fn element(&self, raw: &str) -> Result<u64, CronError> {
        let (range, step) = match raw.split_once('/') {
            Some((range, step)) => {
                let n = digits(step).filter(|n| *n > 0);
                (range, Some(n.ok_or_else(|| self.error(raw))?))
            }
            None => (raw, None),
        };
        let (from, to) = if range == "*" {
            (self.min, self.max)
        } else if let Some((a, b)) = range.split_once('-') {
            (self.number(a)?, self.number(b)?)
        } else {
            let a = self.number(range)?;
            (a, if step.is_some() { self.max } else { a })
        };
        if from > to {
            return Err(self.error(raw));
        }
        let mut bits = 0_u64;
        // A step longer than the field only leaves its first value.
        for value in (from..=to).step_by(step.unwrap_or(1).min(self.max + 1) as usize) {
            bits |= 1 << value;
        }
        Ok(bits)
    }

    fn parse(&self, raw: &str) -> Result<u64, CronError> {
        raw.split(',').try_fold(0_u64, |bits, element| {
            if element.is_empty() {
                return Err(self.error(raw));
            }
            Ok(bits | self.element(element)?)
        })
    }
}

/// A cron schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    minutes: u64,
    hours: u64,
    days: u64,
    months: u64,
    weekdays: u64,
    days_restricted: bool,
    weekdays_restricted: bool,
}

/// The year, month and day of a count of days since 1970-01-01 (the civil calendar of Howard Hinnant).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, u32::try_from(month).unwrap_or(1), u32::try_from(day).unwrap_or(1))
}

/// The count of days since 1970-01-01 of a year, a month and a day.
fn days_of(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn has(bits: u64, value: i64) -> bool {
    u32::try_from(value).is_ok_and(|v| bits & 1_u64.checked_shl(v).unwrap_or_default() != 0)
}

impl Schedule {
    /// The schedule of `expression`.
    ///
    /// # Errors
    ///
    /// [`CronError::Fields`] for an expression without five fields, [`CronError::Value`] for a field with a value it
    /// does not take.
    pub fn parse(expression: &str) -> Result<Schedule, CronError> {
        let expanded = match expression.trim() {
            "@yearly" | "@annually" => "0 0 1 1 *",
            "@monthly" => "0 0 1 * *",
            "@weekly" => "0 0 * * 0",
            "@daily" | "@midnight" => "0 0 * * *",
            "@hourly" => "0 * * * *",
            other => other,
        };
        let parts: Vec<&str> = expanded.split_whitespace().collect();
        if parts.len() != FIELDS.len() {
            return Err(CronError::Fields(parts.len()));
        }
        let mut bits = [0_u64; 5];
        for (slot, (field, raw)) in bits.iter_mut().zip(FIELDS.iter().zip(&parts)) {
            *slot = field.parse(raw)?;
        }
        // Sunday is 0 and 7.
        let weekdays = if bits[4] & (1 << 7) == 0 { bits[4] } else { (bits[4] | 1) & !(1 << 7) };
        Ok(Schedule {
            minutes: bits[0],
            hours: bits[1],
            days: bits[2],
            months: bits[3],
            weekdays,
            days_restricted: !parts[2].starts_with('*'),
            weekdays_restricted: !parts[4].starts_with('*'),
        })
    }

    /// Whether the schedule runs on a day.
    fn runs_on(&self, days: i64) -> bool {
        let (_, _, day) = civil(days);
        let weekday = (days + 4).rem_euclid(7);
        let by_day = has(self.days, i64::from(day));
        let by_weekday = has(self.weekdays, weekday);
        if self.days_restricted && self.weekdays_restricted { by_day || by_weekday } else { by_day && by_weekday }
    }

    /// Whether the schedule runs every hour, so it follows the elapsed time when the clock changes.
    fn every_hour(&self) -> bool {
        self.hours == EVERY_HOUR
    }

    /// The first local time from `from` and before `to` at which the schedule runs. Both are seconds since the epoch
    /// read as wall clock time.
    fn next_local(&self, from: i64, to: i64) -> Option<i64> {
        let mut local = from.div_euclid(MINUTE) * MINUTE + if from.rem_euclid(MINUTE) == 0 { 0 } else { MINUTE };
        while local < to {
            let days = local.div_euclid(DAY);
            let (year, month, _) = civil(days);
            let in_day = local.rem_euclid(DAY);
            let hour = in_day / HOUR;
            local = if !has(self.months, i64::from(month)) {
                let (year, month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
                days_of(year, month, 1) * DAY
            } else if !self.runs_on(days) {
                (days + 1) * DAY
            } else if !has(self.hours, hour) {
                days * DAY + (hour + 1) * HOUR
            } else if !has(self.minutes, (in_day % HOUR) / MINUTE) {
                local + MINUTE
            } else {
                return Some(local);
            };
        }
        None
    }

    /// The first instant, in seconds since the epoch, strictly after `after` at which the schedule runs on the local
    /// clock of `zone`, or `None` when it never runs (the 30th of February) or `after` is over 100,000,000 days from
    /// the epoch.
    #[must_use]
    pub fn next_after(&self, zone: &Zone, after: i64) -> Option<i64> {
        if !(-MAX_INSTANT..=MAX_INSTANT).contains(&after) {
            return None;
        }
        let limit = after + HORIZON;
        let mut from = after + 1;
        // One turn for each time with the same offset.
        while from <= limit {
            let span = zone.span(from);
            let offset = i64::from(span.local.offset);
            let before = span.start.map_or(offset, |start| i64::from(zone.at(start - 1).offset));
            let end = span.end.unwrap_or(limit + 1).min(limit + 1);
            if !self.every_hour()
                && let Some(start) = span.start
            {
                // The times that the clock jumped over run at the change.
                if start == from && start > after && self.next_local(start + before, start + offset).is_some() {
                    return Some(start);
                }
                // Those that it repeats have run already.
                from = from.max(start + before - offset);
            }
            if let Some(local) = self.next_local(from + offset, end + offset) {
                return Some(local - offset);
            }
            from = end;
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds since the epoch of a time in UTC.
    fn at(year: i64, month: u32, day: u32, hour: i64, minute: i64) -> i64 {
        days_of(year, month, day) * DAY + hour * HOUR + minute * MINUTE
    }

    /// The next run of `expression` in the zone `name` after `after`, `None` for a schedule that does not read or a
    /// zone that does not exist.
    fn run(expression: &str, name: &str, after: i64) -> Option<i64> {
        let zone = Zone::named(name)?;
        Schedule::parse(expression).ok()?.next_after(&zone, after)
    }

    #[test]
    fn the_calendar_counts_days_both_ways() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(days_of(2026, 11, 24), 20_781);
        assert_eq!(civil(20_781), (2026, 11, 24));
        assert_eq!(civil(days_of(2028, 2, 29)), (2028, 2, 29));
        assert_eq!(civil(-1), (1969, 12, 31));
        assert_eq!(at(2026, 11, 24, 0, 0), 1_795_478_400);
    }

    #[test]
    fn a_schedule_runs_at_its_next_matching_minute() {
        let start = at(2026, 11, 24, 0, 0);
        let madrid = "Europe/Madrid";
        assert_eq!(run("0 3 * * *", madrid, start), Some(at(2026, 11, 24, 2, 0)));
        assert_eq!(run("*/15 * * * *", "UTC", start), Some(at(2026, 11, 24, 0, 15)));
        assert_eq!(run("@hourly", "UTC", start + 1), Some(at(2026, 11, 24, 1, 0)));
        assert_eq!(run("30 9 * * MON-FRI", "UTC", start), Some(at(2026, 11, 24, 9, 30)));
        assert_eq!(run("0 0 1 JAN *", "UTC", start), Some(at(2027, 1, 1, 0, 0)));
        assert_eq!(run("@weekly", "UTC", start), Some(at(2026, 11, 29, 0, 0)));
        assert_eq!(run("0 12 * * 7", "UTC", start), Some(at(2026, 11, 29, 12, 0)));
        assert_eq!(run("0 0 29 2 *", "UTC", start), Some(at(2028, 2, 29, 0, 0)));
        assert_eq!(run("0 0 30 2 *", "UTC", start), None);
        let early = at(2026, 11, 24, 0, 6);
        assert_eq!(run("5,10-12/2 * * * *", "UTC", early), Some(at(2026, 11, 24, 0, 10)));
        assert_eq!(run("0 0 1/10 * *", "UTC", start), Some(at(2026, 12, 1, 0, 0)));
        assert_eq!(run("0 0 * * *", "Nowhere/City", start), None);
    }

    #[test]
    fn a_restricted_day_of_the_month_and_of_the_week_run_either() {
        // The 1st of each month or every Friday: Friday 27 November comes first.
        let start = at(2026, 11, 24, 0, 0);
        assert_eq!(run("0 0 1 * FRI", "UTC", start), Some(at(2026, 11, 27, 0, 0)));
        assert_eq!(run("0 0 1 * *", "UTC", start), Some(at(2026, 12, 1, 0, 0)));
        // From Saturday 28 November the 1st of December, a Tuesday, comes before the next Friday.
        let saturday = at(2026, 11, 28, 0, 0);
        assert_eq!(run("0 0 1 * FRI", "UTC", saturday), Some(at(2026, 12, 1, 0, 0)));
    }

    #[test]
    fn the_local_clock_moves_with_daylight_saving() {
        let madrid = "Europe/Madrid";
        // In summer Madrid is at +02:00: 03:00 there is 01:00 UTC.
        let summer = at(2026, 7, 1, 0, 0);
        assert_eq!(run("0 3 * * *", madrid, summer), Some(at(2026, 7, 1, 1, 0)));
        // 02:30 does not exist on 29 March 2026: it runs when the clock goes from 02:00 to 03:00, at 01:00 UTC.
        let spring = at(2026, 3, 29, 0, 0);
        assert_eq!(run("30 2 * * *", madrid, spring), Some(at(2026, 3, 29, 1, 0)));
        // It runs once for all the times that it jumped over, and then the next day.
        assert_eq!(run("*/20 2 * * *", madrid, spring), Some(at(2026, 3, 29, 1, 0)));
        assert_eq!(run("*/20 2 * * *", madrid, at(2026, 3, 29, 1, 0)), Some(at(2026, 3, 30, 0, 0)));
        // A schedule for every hour goes on at its minute.
        assert_eq!(run("30 * * * *", madrid, at(2026, 3, 29, 0, 30)), Some(at(2026, 3, 29, 1, 30)));
    }

    #[test]
    fn a_time_that_happens_twice_runs_the_first_time_and_every_hour_runs_both() {
        // On 25 October 2026 at 01:00 UTC the clock of Madrid goes from 03:00 back to 02:00.
        let madrid = "Europe/Madrid";
        let first = at(2026, 10, 25, 0, 30);
        assert_eq!(run("30 2 * * *", madrid, at(2026, 10, 24, 12, 0)), Some(first));
        assert_eq!(run("30 2 * * *", madrid, first), Some(at(2026, 10, 26, 1, 30)));
        assert_eq!(run("30 2 * * *", madrid, at(2026, 10, 25, 1, 0)), Some(at(2026, 10, 26, 1, 30)));
        assert_eq!(run("0 3 * * *", madrid, first), Some(at(2026, 10, 25, 2, 0)));
        // Every minute there is a run, also in the two hours that read the same.
        let mut now = at(2026, 10, 24, 23, 30);
        for _ in 0..240 {
            let next = run("* * * * *", madrid, now);
            assert_eq!(next, Some(now + MINUTE));
            now += MINUTE;
        }
    }

    #[test]
    fn a_rare_day_is_found_and_a_far_instant_has_none() {
        // 2100 is not a leap year, so eight years go by between two 29ths of February.
        assert_eq!(run("0 0 29 2 *", "UTC", at(2096, 3, 1, 0, 0)), Some(at(2104, 2, 29, 0, 0)));
        // A day of the month and a step of the days of the week, which starts with `*`, must both match.
        assert_eq!(run("0 0 29 2 */7", "UTC", at(2026, 1, 1, 0, 0)), Some(at(2032, 2, 29, 0, 0)));
        assert_eq!(run("0 0 31 4,6,9,11 *", "Europe/Madrid", 0), None);
        for far in [i64::MIN, -MAX_INSTANT - 1, MAX_INSTANT + 1, i64::MAX] {
            assert_eq!(run("* * * * *", "Europe/Madrid", far), None);
        }
        for edge in [-MAX_INSTANT, MAX_INSTANT] {
            assert_eq!(run("* * * * *", "UTC", edge), Some(edge + MINUTE));
        }
    }

    #[test]
    fn a_step_longer_than_the_field_leaves_its_first_value() {
        let start = at(2026, 11, 24, 0, 0);
        for step in ["40", "4294967295"] {
            assert_eq!(run(&format!("0 0 1/{step} * *"), "UTC", start), Some(at(2026, 12, 1, 0, 0)));
        }
    }

    #[test]
    fn a_day_the_clock_skips_runs_at_the_first_minute_after_it() {
        // Samoa skipped 30 December 2011: 23:59 on the 29th (UTC−10) was followed by 00:00 on the 31st (UTC+14).
        let last = at(2011, 12, 30, 9, 59);
        assert_eq!(run("* * * * *", "Pacific/Apia", last), Some(at(2011, 12, 30, 10, 0)));
    }

    #[test]
    fn a_schedule_that_does_not_read_says_which_field() {
        assert_eq!(Schedule::parse("* * *"), Err(CronError::Fields(3)));
        let cases = [
            ("60 * * * *", "minute", "60"),
            ("* 24 * * *", "hour", "24"),
            ("* * 0 * *", "day of the month", "0"),
            ("* * * 13 *", "month", "13"),
            ("* * * * 8", "day of the week", "8"),
            ("*/0 * * * *", "minute", "*/0"),
            ("5-1 * * * *", "minute", "5-1"),
            ("1,,2 * * * *", "minute", "1,,2"),
            ("+5 * * * *", "minute", "+5"),
            ("*/+5 * * * *", "minute", "*/+5"),
            ("99999999999 * * * *", "minute", "99999999999"),
            ("- * * * *", "minute", ""),
            ("* * * FOO *", "month", "FOO"),
        ];
        for (expression, field, value) in cases {
            let expected = CronError::Value { field, value: value.to_owned() };
            assert_eq!(Schedule::parse(expression), Err(expected), "{expression}");
        }
        assert_eq!(CronError::Fields(3).to_string(), "a cron schedule has five fields, not 3");
        let value = CronError::Value { field: "minute", value: "60".to_owned() };
        assert_eq!(value.to_string(), "the minute field does not take \"60\"");
        assert!(Schedule::parse("0 0 * * sun").is_ok());
    }
}
