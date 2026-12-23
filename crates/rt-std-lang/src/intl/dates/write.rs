//! The text of each field of a pattern.

use rt_cldr::{Bundle, Value};

use super::calendar::{Calendar, Day};
use super::numerals::Numerals;
use super::periods::Periods;
use super::skeleton::{Field, Item, field_of};
use super::zone::{TimeZone, ZoneName, ZoneNames};
use super::{Moment, Part, PartKind};
use crate::intl::number::symbols::Symbols;

const HOURS_PER_HALF_DAY: u32 = 12;
const DAYS_PER_WEEK: usize = 7;

/// The names and the digits of a locale.
#[derive(Clone, Debug)]
pub(super) struct Names<'a> {
    pub(super) texts: Bundle<'a>,
    /// The path of the calendar in the texts.
    pub(super) path: String,
    pub(super) calendar: Calendar,
    /// The day that starts the week, from 0 for Sunday.
    pub(super) first_weekday: usize,
    pub(super) symbols: Symbols<'a>,
    pub(super) periods: Option<Periods<'a>>,
    pub(super) zone: TimeZone,
    pub(super) zones: ZoneNames<'a>,
}

/// A pattern, with the numbers of the fields that have their own, by letter.
#[derive(Clone, Debug)]
pub(super) struct Pattern {
    pub(super) items: Vec<Item>,
    pub(super) numerals: Vec<(char, Numerals)>,
}

/// What writes a pattern.
struct Writer<'w, 'a> {
    names: &'w Names<'a>,
    pattern: &'w Pattern,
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

impl Names<'_> {
    /// The parts of the text of a moment, each with the letter of its field.
    pub(super) fn parts(&self, pattern: &Pattern, moment: &Moment) -> Vec<(Option<char>, Part)> {
        let writer = Writer { names: self, pattern };
        let mut parts: Vec<(Option<char>, Part)> = Vec::new();
        for item in &pattern.items {
            let (letter, part) = match item {
                Item::Literal(text) => (None, Part { kind: PartKind::Literal, text: text.clone() }),
                Item::Field(letter, count) => {
                    let Some((kind, text)) = writer.field(*letter, *count, moment) else { continue };
                    (Some(*letter), Part { kind, text })
                }
            };
            match parts.last_mut() {
                Some((None, last)) if letter.is_none() => last.text += &part.text,
                _ => parts.push((letter, part)),
            }
        }
        parts
    }
}

impl<'a> Writer<'_, 'a> {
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
                (PartKind::FractionalSecond, self.names.symbols.digits(&digits[..count.min(3)]))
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
                (PartKind::TimeZoneName, self.names.zones.name(self.names.zone, moment.secs, name, &self.names.symbols))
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
            None => self.names.symbols.digits(&format!("{number:0count$}")),
        }
    }

    fn own_numerals(&self, letter: char) -> Option<&Numerals> {
        self.pattern.numerals.iter().find(|(own, _)| *own == letter).map(|(_, numerals)| numerals)
    }

    /// The name at `place` of the first of the tables that has it.
    fn name(&self, tables: &[String], place: usize) -> Option<&'a str> {
        tables.iter().find_map(|table| self.names.texts.str(&format!("{}/{table}/{place}", self.names.path)))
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
            6 if self.names.calendar == Calendar::Hebrew && day.is_leap_year && has_name => 13,
            6.. if self.names.calendar == Calendar::Hebrew && !day.is_leap_year && !has_name => day.month - 1,
            month => month,
        };
        let name = if has_name { self.month_name(context, width, place) } else { None };
        let number = || self.number(letter, i64::try_from(place).unwrap_or_default() + 1, count.min(2));
        let text = name.map_or_else(number, str::to_owned);
        if !day.is_leap_month {
            return text;
        }
        let table = if has_name { format!("{context}/{width}") } else { "numeric/all".to_owned() };
        let pattern = self.names.texts.str(&format!("{}/monthPatterns/{table}/leap", self.names.path));
        pattern.map_or(text.clone(), |pattern| pattern.replace("{0}", &text))
    }

    fn month_name(&self, context: &str, width: &str, place: usize) -> Option<&'a str> {
        if self.names.calendar == Calendar::Dangi && width == "abbreviated" {
            // A locale with long names for the months of Korea and no short ones has no use for those of China.
            let own = self.names.texts.tables(&format!("{}/monthNames/{context}", self.names.path));
            let names = own.iter().find_map(|table| table.get(width).or_else(|| table.get("wide")));
            if let Some(Value::Array(names)) = names {
                return names.get(place)?.as_str();
            }
        }
        self.name(&[format!("monthNames/{context}/{width}")], place)
    }

    fn weekday(&self, letter: char, count: usize, weekday: usize) -> String {
        if matches!(letter, 'e' | 'c') && count < 3 {
            let since_first = (weekday + DAYS_PER_WEEK - self.names.first_weekday) % DAYS_PER_WEEK;
            return self.number(letter, i64::try_from(since_first + 1).unwrap_or_default(), count);
        }
        let width = width_of(count);
        let of_calendar =
            || self.name(&[format!("dayNames/format/{width}"), "dayNames/format/abbreviated".to_owned()], weekday);
        // A locale without names of its own for a day that stands alone uses those of the calendar.
        let usual = || self.names.texts.str(&format!("calendar/gregorian/dayNames/format/{width}/{weekday}"));
        let alone =
            || self.name(&[format!("dayNames/stand-alone/{width}")], weekday).filter(|name| usual() != Some(name));
        let alone = if letter == 'c' { alone() } else { None };
        alone.or_else(of_calendar).unwrap_or_default().to_owned()
    }

    fn day_period(&self, letter: char, count: usize, moment: &Moment) -> String {
        if letter != 'a' {
            let has = |letter: char| {
                self.pattern.items.iter().any(|item| matches!(item, Item::Field(own, _) if *own == letter))
            };
            let is_sharp = (moment.minute == 0 || !has('m')) && (moment.second == 0 || !has('s'));
            let mut names = self.names.periods.into_iter().flat_map(|periods| periods.at(moment.hour, is_sharp));
            let of_width = |width: &str, name: &str| {
                self.names.texts.str(&format!("calendar/gregorian/dayPeriod/format/{width}/{name}"))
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
        self.names.texts.str(&format!("calendar/gregorian/{table}/{place}")).unwrap_or_default().to_owned()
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
