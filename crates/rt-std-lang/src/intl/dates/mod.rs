//! `Intl.DateTimeFormat`.

pub mod calendar;
mod fields;
mod interval;
mod moon;
mod numerals;
mod periods;
mod range;
mod skeleton;
mod umalqura;
mod write;
mod zone;

use std::cell::OnceCell;
use std::fmt;

use rt_cldr::{Bundles, Table, Value};

pub use self::fields::{Digits, Fields, HourCycle, Length, Month, Shown};
pub use self::zone::{TimeZone, ZoneName, primary_zone};

use self::calendar::{Calendar, Day};
use self::interval::{Intervals, Plan};
use self::numerals::Numerals;
use self::periods::Periods;
use self::skeleton::{Item, Patterns, items, skeleton_of};
use self::write::{Names, Pattern};
use self::zone::ZoneNames;
use super::number::symbols::digits;
use super::number::{Source, symbols_of};
use super::tag::region_of;

const MILLISECONDS_PER_SECOND: i64 = 1_000;
const SECONDS_PER_DAY: i64 = 86_400;
/// The letters of the numbers of a date and of a time.
const DATE_LETTERS: &str = "yYurUMLdg";
const TIME_LETTERS: &str = "hHkKmsS";

/// What a part of a date is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    /// What goes between the fields.
    Literal,
    /// `era`.
    Era,
    /// `year`.
    Year,
    /// `relatedYear`: the Gregorian year of a calendar whose years have names.
    RelatedYear,
    /// `yearName`.
    YearName,
    /// `month`.
    Month,
    /// `weekday`.
    Weekday,
    /// `day`.
    Day,
    /// `dayPeriod`.
    DayPeriod,
    /// `hour`.
    Hour,
    /// `minute`.
    Minute,
    /// `second`.
    Second,
    /// `fractionalSecond`.
    FractionalSecond,
    /// `timeZoneName`.
    TimeZoneName,
}

impl PartKind {
    /// The `type` that `formatToParts` gives.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PartKind::Literal => "literal",
            PartKind::Era => "era",
            PartKind::Year => "year",
            PartKind::RelatedYear => "relatedYear",
            PartKind::YearName => "yearName",
            PartKind::Month => "month",
            PartKind::Weekday => "weekday",
            PartKind::Day => "day",
            PartKind::DayPeriod => "dayPeriod",
            PartKind::Hour => "hour",
            PartKind::Minute => "minute",
            PartKind::Second => "second",
            PartKind::FractionalSecond => "fractionalSecond",
            PartKind::TimeZoneName => "timeZoneName",
        }
    }
}

/// A part of the text of a date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// What it is.
    pub kind: PartKind,
    /// Its text.
    pub text: String,
}

/// What separates `AM` from the hour in CLDR.
const NARROW_SPACE: char = '\u{202f}';

/// The options, already resolved.
#[derive(Clone, Copy, Debug)]
pub struct DateOptions<'o> {
    /// The numbering system.
    pub numbering: &'o str,
    /// The calendar.
    pub calendar: Calendar,
    /// The hours, if they are written.
    pub hours: HourCycle,
    /// What is written.
    pub shown: Shown,
    /// The time zone.
    pub zone: TimeZone,
}

/// A formatter of dates for a locale.
#[derive(Clone, Debug)]
pub struct DateTimeFormat<'a> {
    names: Names<'a>,
    eras: Vec<[i64; 3]>,
    pattern: Pattern,
    /// Whether the first year of an era has a name in the patterns with letters.
    names_first_year: bool,
    /// How two dates are written, once somebody asks for it.
    intervals: OnceCell<Intervals>,
}

/// A moment, as the clock of a zone and a calendar show it.
#[derive(Clone, Copy, Debug)]
struct Moment {
    /// The seconds since the epoch.
    secs: i64,
    day: Day,
    /// From 0, the Sunday.
    weekday: usize,
    hour: u32,
    minute: u32,
    second: u32,
    millisecond: u32,
}

/// The first days of the eras of Japan, in order: the year, the month and the day.
#[must_use]
pub fn japanese_eras(bundles: &Bundles<'_>) -> Vec<[i64; 3]> {
    let eras = || {
        let calendars = bundles.supplemental("supplementalData")?.get("calendarData")?.as_table()?;
        calendars.get("japanese")?.as_table()?.get("eras")?.as_table()
    };
    let start = |era: Value<'_>| {
        let start: Vec<i64> = era.as_table()?.get("start")?.as_ints()?.iter().map(i64::from).collect();
        <[i64; 3]>::try_from(start).ok()
    };
    let mut all: Vec<[i64; 3]> = eras().into_iter().flat_map(Table::iter).filter_map(|(_, era)| start(era)).collect();
    all.sort_unstable();
    all
}

/// The numbers of the fields `letters` in the systems `d=hanidays`, or `hebr` for all of them.
fn numerals(bundles: &Bundles<'_>, own: &str, letters: &str) -> Vec<(char, Numerals)> {
    let mut numerals = Vec::new();
    for one in own.split(';') {
        let (fields, name) = one.split_once('=').unwrap_or((letters, one));
        let system = match name {
            "hebr" => Numerals::Hebrew,
            "hanidays" => Numerals::ChineseDays,
            "jpanyear" => Numerals::JapaneseYear,
            _ => Numerals::Digits(digits(bundles, name)),
        };
        numerals.extend(fields.chars().map(|letter| (letter, system.clone())));
    }
    numerals
}

/// The day that starts the week, from 0 for Sunday: Monday in ISO 8601, and that of the region in the others.
fn first_weekday(bundles: &Bundles<'_>, locale: &str, calendar: Calendar) -> usize {
    if calendar == Calendar::Iso8601 {
        return 1;
    }
    let weeks = bundles.supplemental("supplementalData").and_then(|table| table.get("weekData")?.as_table());
    let of = |region: &str| {
        let first = weeks?.get(region)?.as_ints()?.iter().next()?;
        usize::try_from(first).ok()?.checked_sub(1)
    };
    of(&region_of(bundles, locale)).or_else(|| of("001")).unwrap_or_default()
}

/// The pattern of `items`. Its year is the one of `jpanyear` when it goes with its letter and has no numbers of its own.
fn pattern(items: Vec<Item>, mut numerals: Vec<(char, Numerals)>, names_first_year: bool) -> Pattern {
    let has_year_in_letters = || items.iter().any(|item| matches!(item, Item::Literal(text) if text.contains('年')));
    if names_first_year && numerals.is_empty() && has_year_in_letters() {
        numerals.push(('y', Numerals::JapaneseYear));
    }
    Pattern { items, numerals }
}

/// The numbers of a clock.
fn small(number: i64) -> u32 {
    u32::try_from(number).unwrap_or_default()
}

impl<'a> DateTimeFormat<'a> {
    /// The formatter of a locale written as CLDR does (`es_MX`).
    #[must_use]
    pub fn new(bundles: &Bundles<'a>, locale: &str, options: &DateOptions<'_>) -> DateTimeFormat<'a> {
        let table = options.calendar.table();
        let symbols = symbols_of(bundles, locale, options.numbering);
        let chosen = fields::chosen(bundles, (locale, table), symbols.decimal, options.hours, &options.shown);
        let of_date = chosen.of_date.map(|own| numerals(bundles, own, DATE_LETTERS));
        let of_time = chosen.of_time.map(|own| numerals(bundles, own, TIME_LETTERS));
        let own: Vec<(char, Numerals)> = of_date.into_iter().chain(of_time).flatten().collect();
        let names_first_year = options.calendar == Calendar::Japanese && locale.split('_').next() == Some("ja");
        DateTimeFormat {
            pattern: pattern(chosen.items, own, names_first_year),
            names_first_year,
            eras: if options.calendar == Calendar::Japanese { japanese_eras(bundles) } else { Vec::new() },
            names: Names {
                texts: bundles.open("locales", locale),
                path: format!("calendar/{table}"),
                calendar: options.calendar,
                first_weekday: first_weekday(bundles, locale, options.calendar),
                symbols,
                periods: Periods::new(bundles, locale),
                zone: options.zone,
                zones: ZoneNames::new(bundles, locale),
            },
            intervals: OnceCell::new(),
        }
    }

    fn moment(&self, time: i64) -> Moment {
        let secs = time.div_euclid(MILLISECONDS_PER_SECOND);
        let local = secs + i64::from(self.names.zone.at(secs).offset);
        let (day, of_day) = (local.div_euclid(SECONDS_PER_DAY), local.rem_euclid(SECONDS_PER_DAY));
        Moment {
            secs,
            day: self.names.calendar.day(day, &self.eras),
            // 1970-01-01 was a Thursday.
            weekday: usize::try_from((day + 4).rem_euclid(7)).unwrap_or_default(),
            hour: small(of_day / 3_600),
            minute: small(of_day / 60 % 60),
            second: small(of_day % 60),
            millisecond: small(time.rem_euclid(MILLISECONDS_PER_SECOND)),
        }
    }

    /// The parts of the text of `time`, in milliseconds since the epoch.
    #[must_use]
    pub fn parts(&self, time: i64) -> Vec<Part> {
        self.names.parts(&self.pattern, &self.moment(time)).into_iter().map(|(_, part)| part).collect()
    }

    /// The text of `time`. The narrow space that CLDR writes before `AM` is a space here, as in Node and in browsers:
    /// programs that read the hour look for it. The parts keep the narrow one.
    #[must_use]
    pub fn format(&self, time: i64) -> String {
        self.parts(time).into_iter().map(|part| part.text.replace(NARROW_SPACE, " ")).collect()
    }

    /// The letters of the fields of its pattern, with how many times each one is.
    pub fn letters(&self) -> impl Iterator<Item = (char, usize)> {
        self.pattern.items.iter().filter_map(|item| match item {
            Item::Field(letter, count) => Some((*letter, *count)),
            Item::Literal(_) => None,
        })
    }

    /// The text of the time from `start` to `end`. Two that are shown the same have the text of [`Self::format`].
    #[must_use]
    pub fn format_range(&self, start: i64, end: i64) -> String {
        let parts = self.range_parts(start, end);
        if parts.iter().all(|(source, _)| *source == Source::Shared) {
            return self.format(start);
        }
        parts.into_iter().map(|(_, part)| part.text).collect()
    }

    /// The parts of the text of the time from `start` to `end`. Two that are shown the same are written once.
    #[must_use]
    pub fn range_parts(&self, start: i64, end: i64) -> Vec<(Source, Part)> {
        let intervals = self.intervals.get_or_init(|| {
            let table = self.names.calendar.table();
            let patterns = Patterns::new(&self.names.texts, table, self.names.symbols.decimal);
            Intervals::new(&self.names.texts, table, &patterns, &skeleton_of(&self.pattern.items))
        });
        let (from, to) = (self.moment(start), self.moment(end));
        let written = |text: &str, moment: &Moment| {
            self.names.parts(&pattern(items(text), Vec::new(), self.names_first_year), moment)
        };
        let two = |first: &str, second: &str, between: &str| {
            let mut parts = written(first, &from);
            parts.extend(literal(between));
            parts.extend(written(second, &to));
            parts
        };
        let parts = match intervals.plan(&from, &to) {
            Plan::Same => Vec::new(),
            Plan::Parts(first, second) => two(&first, &second, ""),
            Plan::Whole(pattern, date) => {
                let (before, rest) = intervals.fallback.split_once("{0}").unwrap_or_default();
                let (between, after) = rest.split_once("{1}").unwrap_or((rest, ""));
                let (day, end) = date.as_deref().and_then(|date| date.split_once("{0}")).unwrap_or_default();
                let mut parts = written(day, &from);
                parts.extend(literal(before));
                parts.extend(two(&pattern, &pattern, between));
                parts.extend(literal(after));
                parts.extend(written(end, &from));
                parts
            }
        };
        range::with_sources(parts).unwrap_or_else(|| self.parts(start).into_iter().map(shared).collect())
    }
}

fn shared(part: Part) -> (Source, Part) {
    (Source::Shared, part)
}

/// What goes between two dates, if there is anything.
fn literal(text: &str) -> Option<(Option<char>, Part)> {
    (!text.is_empty()).then(|| (None, Part { kind: PartKind::Literal, text: text.to_owned() }))
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}={}", self.kind.name(), self.text)
    }
}
