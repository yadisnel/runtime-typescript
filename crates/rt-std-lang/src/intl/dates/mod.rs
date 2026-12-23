//! `Intl.DateTimeFormat`.

pub mod calendar;
mod fields;
mod moon;
mod numerals;
mod periods;
mod skeleton;
mod umalqura;
mod zone;

use std::fmt;

use rt_cldr::{Bundle, Bundles, Table, Value};

pub use self::fields::{Digits, Fields, HourCycle, Length, Month, Shown};
pub use self::zone::{TimeZone, ZoneName};

use self::calendar::{Calendar, Day};
use self::numerals::Numerals;
use self::periods::Periods;
use self::skeleton::{Field, Item, field_of};
use self::zone::ZoneNames;
use super::number::symbols::{Symbols, digits};
use super::number::symbols_of;

const MILLISECONDS_PER_SECOND: i64 = 1_000;
const SECONDS_PER_DAY: i64 = 86_400;
const HOURS_PER_HALF_DAY: u32 = 12;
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
    texts: Bundle<'a>,
    /// The path of the calendar in the texts.
    path: String,
    calendar: Calendar,
    eras: Vec<[i64; 3]>,
    symbols: Symbols<'a>,
    /// The numbers of the fields that have their own, by letter.
    numerals: Vec<(char, Numerals)>,
    items: Vec<Item>,
    periods: Option<Periods<'a>>,
    zone: TimeZone,
    zone_names: ZoneNames<'a>,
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

/// The key of a width that a letter has `count` times.
fn width_of(count: usize) -> &'static str {
    match count {
        4 => "wide",
        5 => "narrow",
        6 => "short",
        _ => "abbreviated",
    }
}

/// The numbers of a clock.
fn small(number: i64) -> u32 {
    u32::try_from(number).unwrap_or_default()
}

impl<'a> DateTimeFormat<'a> {
    /// The formatter of a locale written as CLDR does (`es_MX`).
    #[must_use]
    pub fn new(bundles: &Bundles<'a>, locale: &str, options: &DateOptions<'_>) -> DateTimeFormat<'a> {
        let texts = bundles.open("locales", locale);
        let table = options.calendar.table();
        let symbols = symbols_of(bundles, locale, options.numbering);
        let decimal = symbols_of(bundles, locale, options.numbering).decimal;
        let chosen = fields::chosen(bundles, (locale, table), decimal, options.hours, &options.shown);
        let of_date = chosen.of_date.map(|own| numerals(bundles, own, DATE_LETTERS));
        let of_time = chosen.of_time.map(|own| numerals(bundles, own, TIME_LETTERS));
        let mut own: Vec<(char, Numerals)> = of_date.into_iter().chain(of_time).flatten().collect();
        let has_year_in_letters =
            chosen.items.iter().any(|item| matches!(item, Item::Literal(text) if text.contains('年')));
        let is_japanese = options.calendar == Calendar::Japanese && locale.split('_').next() == Some("ja");
        if is_japanese && has_year_in_letters && own.is_empty() {
            own.push(('y', Numerals::JapaneseYear));
        }
        DateTimeFormat {
            path: format!("calendar/{table}"),
            calendar: options.calendar,
            eras: if options.calendar == Calendar::Japanese { japanese_eras(bundles) } else { Vec::new() },
            symbols,
            numerals: own,
            items: chosen.items,
            periods: Periods::new(bundles, locale),
            zone: options.zone,
            zone_names: ZoneNames::new(bundles, locale),
            texts,
        }
    }

    fn moment(&self, time: i64) -> Moment {
        let secs = time.div_euclid(MILLISECONDS_PER_SECOND);
        let local = secs + i64::from(self.zone.at(secs).offset);
        let (day, of_day) = (local.div_euclid(SECONDS_PER_DAY), local.rem_euclid(SECONDS_PER_DAY));
        Moment {
            secs,
            day: self.calendar.day(day, &self.eras),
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
        let moment = self.moment(time);
        let mut parts: Vec<Part> = Vec::new();
        for item in &self.items {
            let part = match item {
                Item::Literal(text) => Part { kind: PartKind::Literal, text: text.clone() },
                Item::Field(letter, count) => {
                    let Some((kind, text)) = self.field(*letter, *count, &moment) else { continue };
                    Part { kind, text }
                }
            };
            match parts.last_mut() {
                Some(last) if last.kind == PartKind::Literal && part.kind == PartKind::Literal => {
                    last.text += &part.text;
                }
                _ => parts.push(part),
            }
        }
        parts
    }

    /// The text of `time`.
    #[must_use]
    pub fn format(&self, time: i64) -> String {
        self.parts(time).into_iter().map(|part| part.text).collect()
    }

    fn field(&self, letter: char, count: usize, moment: &Moment) -> Option<(PartKind, String)> {
        let day = &moment.day;
        let number = |number: u32| self.number(letter, i64::from(number), count);
        Some(match field_of(letter)? {
            Field::Era => (PartKind::Era, self.era(day, count)),
            Field::Year => self.year(letter, count, day),
            Field::Month => (PartKind::Month, self.month(letter, count, day)),
            Field::Weekday => (PartKind::Weekday, self.weekday(letter, count, moment.weekday)),
            Field::Day => (PartKind::Day, self.number(letter, day.day, count)),
            Field::DayPeriod => (PartKind::DayPeriod, self.day_period(letter, count, moment)),
            Field::Hour => (PartKind::Hour, number(hour(letter, moment.hour))),
            Field::Minute => (PartKind::Minute, number(moment.minute)),
            Field::Second => (PartKind::Second, number(moment.second)),
            Field::Fraction => {
                let digits = format!("{:03}", moment.millisecond);
                (PartKind::FractionalSecond, self.symbols.digits(&digits[..count.min(3)]))
            }
            Field::Zone => {
                let name = match (letter, count >= 4) {
                    ('z', false) => ZoneName::Short,
                    ('z', true) => ZoneName::Long,
                    ('v', false) => ZoneName::ShortGeneric,
                    ('v', true) => ZoneName::LongGeneric,
                    (_, false) => ZoneName::ShortOffset,
                    (_, true) => ZoneName::LongOffset,
                };
                (PartKind::TimeZoneName, self.zone_names.name(self.zone, moment.secs, name, &self.symbols))
            }
            Field::Quarter | Field::WeekOfYear | Field::WeekOfMonth | Field::DayOfYear | Field::WeekdayInMonth => {
                return None;
            }
        })
    }

    /// A number of at least `count` digits, as the field of `letter` writes them.
    fn number(&self, letter: char, number: i64, count: usize) -> String {
        match self.own_numerals(letter) {
            Some(numerals) => numerals.write(usize::try_from(number).unwrap_or_default()),
            None => self.symbols.digits(&format!("{number:0count$}")),
        }
    }

    fn own_numerals(&self, letter: char) -> Option<&Numerals> {
        self.numerals.iter().find(|(own, _)| *own == letter).map(|(_, numerals)| numerals)
    }

    /// The name at `place` of the first of the tables that has it.
    fn name(&self, tables: &[String], place: usize) -> Option<&'a str> {
        tables.iter().find_map(|table| self.texts.str(&format!("{}/{table}/{place}", self.path)))
    }

    fn era(&self, day: &Day, count: usize) -> String {
        let width = width_of(count);
        let name = self.name(&[format!("eras/{width}"), "eras/abbreviated".to_owned()], day.era);
        name.map_or_else(|| self.number('G', i64::try_from(day.era).unwrap_or_default(), 1), str::to_owned)
    }

    fn year(&self, letter: char, count: usize, day: &Day) -> (PartKind, String) {
        match letter {
            'U' => {
                let name = self.name(&["cyclicNameSets/years/format/abbreviated".to_owned()], day.cyclic);
                (PartKind::YearName, name.map_or_else(|| self.number(letter, day.year, 1), str::to_owned))
            }
            'r' => (PartKind::RelatedYear, self.number(letter, day.related_year, count)),
            _ if count == 2 && self.own_numerals(letter).is_none() => {
                (PartKind::Year, self.number(letter, day.year.rem_euclid(100), count))
            }
            _ => (PartKind::Year, self.number(letter, day.year, count)),
        }
    }

    fn month(&self, letter: char, count: usize, day: &Day) -> String {
        let context = if letter == 'L' { "stand-alone" } else { "format" };
        let width = width_of(count);
        let has_name = count >= 3;
        // The month 6 of a Hebrew year has another name in a leap one, and no common year has the 5.
        let place = match day.month {
            6 if self.calendar == Calendar::Hebrew && day.is_leap_year && has_name => 13,
            6.. if self.calendar == Calendar::Hebrew && !day.is_leap_year && !has_name => day.month - 1,
            month => month,
        };
        let name = if has_name { self.month_name(context, width, place) } else { None };
        let number = || self.number(letter, i64::try_from(place).unwrap_or_default() + 1, count.min(2));
        let text = name.map_or_else(number, str::to_owned);
        if !day.is_leap_month {
            return text;
        }
        let table = if has_name { format!("{context}/{width}") } else { "numeric/all".to_owned() };
        let pattern = self.texts.str(&format!("{}/monthPatterns/{table}/leap", self.path));
        pattern.map_or(text.clone(), |pattern| pattern.replace("{0}", &text))
    }

    fn month_name(&self, context: &str, width: &str, place: usize) -> Option<&'a str> {
        if self.calendar == Calendar::Dangi && width == "abbreviated" {
            // A locale with long names for the months of Korea and no short ones has no use for those of China.
            let own = self.texts.tables(&format!("{}/monthNames/{context}", self.path));
            let names = own.iter().find_map(|table| table.get(width).or_else(|| table.get("wide")));
            if let Some(Value::Array(names)) = names {
                return names.get(place)?.as_str();
            }
        }
        self.name(&[format!("monthNames/{context}/{width}")], place)
    }

    fn weekday(&self, letter: char, count: usize, weekday: usize) -> String {
        let context = if letter == 'E' { "format" } else { "stand-alone" };
        let tables = [format!("dayNames/{context}/{}", width_of(count)), "dayNames/format/abbreviated".to_owned()];
        self.name(&tables, weekday).unwrap_or_default().to_owned()
    }

    fn day_period(&self, letter: char, count: usize, moment: &Moment) -> String {
        if letter != 'a' {
            let has =
                |letter: char| self.items.iter().any(|item| matches!(item, Item::Field(own, _) if *own == letter));
            let is_sharp = (moment.minute == 0 || !has('m')) && (moment.second == 0 || !has('s'));
            let mut names = self.periods.into_iter().flat_map(|periods| periods.at(moment.hour, is_sharp));
            let of_width = |width: &str, name: &str| {
                self.texts.str(&format!("calendar/gregorian/dayPeriod/format/{width}/{name}"))
            };
            let name = names.find_map(|name| of_width(width_of(count), name).or_else(|| of_width("abbreviated", name)));
            if let Some(name) = name {
                return name.to_owned();
            }
        }
        let place = usize::from(moment.hour >= HOURS_PER_HALF_DAY);
        let table = match count {
            4 => "AmPmMarkers",
            5 => "AmPmMarkersNarrow",
            _ => "AmPmMarkersAbbr",
        };
        self.texts.str(&format!("calendar/gregorian/{table}/{place}")).unwrap_or_default().to_owned()
    }
}

/// The hour that a letter writes.
fn hour(letter: char, hour: u32) -> u32 {
    let of_half = hour % HOURS_PER_HALF_DAY;
    match letter {
        'h' if of_half == 0 => HOURS_PER_HALF_DAY,
        'h' | 'K' => of_half,
        'k' if hour == 0 => 2 * HOURS_PER_HALF_DAY,
        _ => hour,
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}={}", self.kind.name(), self.text)
    }
}
