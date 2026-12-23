//! `Date` (019 FR-010): the texts that `Date.parse` reads, and the time zone of the program. Instants and local times are
//! in milliseconds; a local time is the instant at which a clock in UTC shows the same.

use rt_tz::Zone;

include!(concat!(env!("OUT_DIR"), "/zone_names.rs"));

const MS_PER_SECOND: i64 = 1000;
const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 3600;
const SECONDS_PER_DAY: i64 = 86_400;
/// The instants of `Date` go this far from the epoch.
const LIMIT_MS: i64 = 8_640_000_000_000_000;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The zone that `TZ` names, with or without a colon before it: UTC without `TZ`, and for a name that the database does
/// not have (JD-012).
///
/// # Panics
///
/// When the database has no UTC, a defect of its generator.
#[must_use]
pub fn zone(name: Option<&str>) -> Zone {
    let named = name.and_then(|name| Zone::named(name.strip_prefix(':').unwrap_or(name)));
    named.unwrap_or_else(|| Zone::named("UTC").expect("the database has UTC"))
}

/// What the clocks of `zone` add to UTC at an instant.
#[must_use]
pub fn offset(zone: &Zone, time: i64) -> i64 {
    i64::from(zone.at(time.div_euclid(MS_PER_SECOND)).offset) * MS_PER_SECOND
}

/// What the clocks of `zone` add to UTC when they show a local time: before the change for a time that they jump over,
/// and at the first one of a time that they show twice.
#[must_use]
pub fn offset_of_local(zone: &Zone, local: i64) -> i64 {
    let seconds = local.div_euclid(MS_PER_SECOND);
    (seconds - zone.utc_of(seconds)) * MS_PER_SECOND
}

/// The English name of the time that `zone` has at an instant, `Central European Standard Time`, or `GMT+03:00` for a
/// zone without a name.
#[must_use]
pub fn zone_name(zone: &Zone, time: i64) -> String {
    let seconds = time.div_euclid(MS_PER_SECOND);
    let names = NAMES.binary_search_by(|(name, _)| (*name).cmp(zone.name())).ok().map(|at| NAMES[at].1);
    let name = names.and_then(|[standard, summer]| if is_summer(zone, seconds) { summer } else { standard });
    name.map_or_else(|| gmt(zone.at(seconds).offset), str::to_owned)
}

/// Whether the clocks are ahead of the standard time. The database says that Ireland has its standard time in summer,
/// and that its clocks go back in winter.
fn is_summer(zone: &Zone, seconds: i64) -> bool {
    let span = zone.span(seconds);
    let other = span.end.map(|end| zone.at(end)).filter(|other| other.dst != span.local.dst);
    let is_back = |standard: i32, saving: i32| saving < standard;
    match other {
        Some(standard) if span.local.dst => !is_back(standard.offset, span.local.offset),
        Some(saving) => is_back(span.local.offset, saving.offset),
        None => span.local.dst,
    }
}

/// An offset in seconds as `GMT+03:00`.
fn gmt(offset: i32) -> String {
    let minutes = offset.unsigned_abs() / 60;
    format!("GMT{}{:02}:{:02}", if offset < 0 { '-' } else { '+' }, minutes / 60, minutes % 60)
}

/// `Date.parse(text)`: the instant of a text in the format of ECMAScript, which is one of ISO 8601, or in that of
/// `toString` or `toUTCString`; NaN for any other text. A time without an offset is of `zone`, and a date without a time
/// is of UTC.
#[must_use]
pub fn parse(text: &str, zone: &Zone) -> f64 {
    let written = whole(text, Reader::iso).or_else(|| whole(text, Reader::shown));
    written.and_then(|written| written.instant(zone)).map_or(f64::NAN, number)
}

/// What `format` reads of a text, when it reads all of it.
fn whole<'t>(text: &'t str, format: fn(&mut Reader<'t>) -> Option<Written>) -> Option<Written> {
    let mut reader = Reader(text.as_bytes());
    format(&mut reader).filter(|_| reader.0.is_empty())
}

/// A number of milliseconds within the limit, which a double has exactly.
fn number(time: i64) -> f64 {
    const HIGH_UNIT: f64 = 4_294_967_296.0;
    let high = i32::try_from(time >> 32).unwrap_or_default();
    let low = u32::try_from(time & 0xffff_ffff).unwrap_or_default();
    f64::from(high) * HIGH_UNIT + f64::from(low)
}

/// A date and a time as a text has them.
struct Written {
    /// From the epoch, by the clock of the text.
    seconds: i64,
    milliseconds: i64,
    /// Seconds east of UTC; none for a time of the zone of the program.
    offset: Option<i64>,
}

impl Written {
    fn instant(&self, zone: &Zone) -> Option<i64> {
        let seconds = self.offset.map_or_else(|| zone.utc_of(self.seconds), |offset| self.seconds - offset);
        let time = seconds * MS_PER_SECOND + self.milliseconds;
        (time.abs() <= LIMIT_MS).then_some(time)
    }
}

/// The days from the epoch to a date, whose month is from 1; none for one that the calendar does not have.
fn days(year: i64, month: i64, day: i64) -> Option<i64> {
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        2 => 28 + i64::from(is_leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=length).contains(&day) {
        return None;
    }
    // The years start in March, so a leap day is the last one.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    Some(year * 365 + leap_days + (month * 153 + 2) / 5 + day - 1 - 719_468)
}

/// What is left of a text to read.
struct Reader<'t>(&'t [u8]);

impl Reader<'_> {
    fn eat(&mut self, text: &str) -> Option<()> {
        self.0 = self.0.strip_prefix(text.as_bytes())?;
        Some(())
    }

    /// The number of the digits that come, from `least` to `most` of them.
    fn digits(&mut self, least: usize, most: usize) -> Option<i64> {
        let found = self.0.iter().take(most).take_while(|byte| byte.is_ascii_digit()).count();
        if found < least {
            return None;
        }
        let (digits, rest) = self.0.split_at(found);
        self.0 = rest;
        Some(digits.iter().fold(0, |number, digit| number * 10 + i64::from(digit - b'0')))
    }

    /// The number of two digits, up to `last`.
    fn two(&mut self, last: i64) -> Option<i64> {
        self.digits(2, 2).filter(|number| *number <= last)
    }

    /// 1 for a `+` and -1 for a `-`.
    fn sign(&mut self) -> Option<i64> {
        let sign = match self.0.first()? {
            b'+' => 1,
            b'-' => -1,
            _ => return None,
        };
        self.0 = &self.0[1..];
        Some(sign)
    }

    /// The place of the name that comes, from 1.
    fn one_of(&mut self, names: &[&str]) -> Option<i64> {
        let at = names.iter().position(|name| self.0.starts_with(name.as_bytes()))?;
        self.eat(names[at])?;
        i64::try_from(at + 1).ok()
    }

    /// `2026-12-22T18:45:06.123+01:00`, with the parts that the format lets out.
    fn iso(&mut self) -> Option<Written> {
        let year = match self.sign() {
            Some(sign) => sign * self.digits(6, 6).filter(|year| sign > 0 || *year > 0)?,
            None => self.digits(4, 4)?,
        };
        let mut date = [1; 2];
        for part in &mut date {
            if self.eat("-").is_none() {
                break;
            }
            *part = self.digits(2, 2)?;
        }
        let day = days(year, date[0], date[1])? * SECONDS_PER_DAY;
        if self.eat("T").is_none() {
            return Some(Written { seconds: day, milliseconds: 0, offset: Some(0) });
        }
        let (hour, minute) = (self.two(24)?, self.after_colon()?);
        let (mut second, mut milliseconds) = (0, 0);
        if self.0.starts_with(b":") {
            second = self.after_colon()?;
            milliseconds = if self.eat(".").is_some() { self.fraction()? } else { 0 };
        }
        if hour == 24 && (minute, second, milliseconds) != (0, 0, 0) {
            return None;
        }
        let offset = if self.eat("Z").is_some() {
            Some(0)
        } else if let Some(sign) = self.sign() {
            Some(sign * (self.two(23)? * SECONDS_PER_HOUR + self.after_colon()? * SECONDS_PER_MINUTE))
        } else {
            None
        };
        let seconds = day + hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE + second;
        Some(Written { seconds, milliseconds, offset })
    }

    /// The minutes or the seconds after a colon.
    fn after_colon(&mut self) -> Option<i64> {
        self.eat(":")?;
        self.two(59)
    }

    /// The whole milliseconds of the digits of a fraction.
    fn fraction(&mut self) -> Option<i64> {
        let found = self.0.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let (digits, rest) = self.0.split_at(found);
        self.0 = rest;
        let place = |at: usize| digits.get(at).map_or(0, |digit| i64::from(digit - b'0'));
        (found > 0).then(|| place(0) * 100 + place(1) * 10 + place(2))
    }

    /// `Tue Dec 22 2026 18:45:06 GMT+0100 (Central European Standard Time)` or `Tue, 22 Dec 2026 17:45:06 GMT`.
    fn shown(&mut self) -> Option<Written> {
        self.one_of(&WEEKDAYS)?;
        let is_utc = self.eat(",").is_some();
        self.eat(" ")?;
        let (month, day) = if is_utc {
            let day = self.digits(2, 2)?;
            self.eat(" ")?;
            (self.one_of(&MONTHS)?, day)
        } else {
            let month = self.one_of(&MONTHS)?;
            self.eat(" ")?;
            (month, self.digits(2, 2)?)
        };
        self.eat(" ")?;
        let sign = if self.eat("-").is_some() { -1 } else { 1 };
        let year = sign * self.digits(4, 6)?;
        self.eat(" ")?;
        let (hour, minute, second) = (self.two(23)?, self.after_colon()?, self.after_colon()?);
        self.eat(" GMT")?;
        let offset = if is_utc { 0 } else { self.offset_and_name()? };
        let time = hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE + second;
        let seconds = days(year, month, day)? * SECONDS_PER_DAY + time;
        Some(Written { seconds, milliseconds: 0, offset: Some(offset) })
    }

    /// `+0100`, and the name of the zone in brackets, which says nothing more.
    fn offset_and_name(&mut self) -> Option<i64> {
        let offset = self.sign()? * (self.two(23)? * SECONDS_PER_HOUR + self.two(59)? * SECONDS_PER_MINUTE);
        if self.eat(" (").is_some() {
            self.0 = self.0.strip_suffix(b")").map(|_| &[][..])?;
        }
        Some(offset)
    }
}
