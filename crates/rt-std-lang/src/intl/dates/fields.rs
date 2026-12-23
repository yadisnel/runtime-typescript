//! What to write of a date, and the pattern that a locale has for it.

use rt_cldr::Bundles;

use super::skeleton::{Hours, Item, Patterns, items, joint, standard};
use super::zone::ZoneName;
use crate::intl::list::Width;

/// How a number is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Digits {
    /// `numeric`.
    Numeric,
    /// `2-digit`.
    Two,
}

/// How a month is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Month {
    /// With its number.
    Number(Digits),
    /// With its name.
    Name(Width),
}

/// The hours of a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HourCycle {
    /// From 0 to 11.
    H11,
    /// From 1 to 12.
    H12,
    /// From 0 to 23.
    H23,
    /// From 1 to 24.
    H24,
}

/// The fields of a date that are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fields {
    /// `weekday`.
    pub weekday: Option<Width>,
    /// `era`.
    pub era: Option<Width>,
    /// `year`.
    pub year: Option<Digits>,
    /// `month`.
    pub month: Option<Month>,
    /// `day`.
    pub day: Option<Digits>,
    /// `dayPeriod`.
    pub day_period: Option<Width>,
    /// `hour`.
    pub hour: Option<Digits>,
    /// `minute`.
    pub minute: Option<Digits>,
    /// `second`.
    pub second: Option<Digits>,
    /// `fractionalSecondDigits`, 0 without it.
    pub fraction: usize,
    /// `timeZoneName`.
    pub zone: Option<ZoneName>,
}

/// `dateStyle` and `timeStyle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    /// `full`.
    Full,
    /// `long`.
    Long,
    /// `medium`.
    Medium,
    /// `short`.
    Short,
}

/// What is written of a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// These fields.
    Fields(Fields),
    /// The usual date and the usual time of the locale, of a length each.
    Styles {
        /// `dateStyle`.
        date: Option<Length>,
        /// `timeStyle`.
        time: Option<Length>,
    },
}

impl HourCycle {
    /// The one of a name such as `h23`.
    #[must_use]
    pub fn named(name: &str) -> Option<HourCycle> {
        [HourCycle::H11, HourCycle::H12, HourCycle::H23, HourCycle::H24].into_iter().find(|cycle| cycle.name() == name)
    }

    /// Its name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            HourCycle::H11 => "h11",
            HourCycle::H12 => "h12",
            HourCycle::H23 => "h23",
            HourCycle::H24 => "h24",
        }
    }

    /// The letter of its hours in a pattern.
    pub(super) fn letter(self) -> char {
        match self {
            HourCycle::H11 => 'K',
            HourCycle::H12 => 'h',
            HourCycle::H23 => 'H',
            HourCycle::H24 => 'k',
        }
    }

    fn of_letter(letter: char) -> Option<HourCycle> {
        [HourCycle::H11, HourCycle::H12, HourCycle::H23, HourCycle::H24].into_iter().find(|one| one.letter() == letter)
    }

    /// The usual one of a locale written as CLDR does, whose region is `region`.
    #[must_use]
    pub fn usual(bundles: &Bundles<'_>, locale: &str, region: &str) -> HourCycle {
        let language = locale.split('_').next().unwrap_or(locale);
        let usual = |key: &str| {
            let times = bundles.supplemental("supplementalData")?.get("timeData")?.as_table()?;
            times.get(key)?.as_table()?.get("preferred")?.as_str()?.chars().next()
        };
        let letter = usual(&format!("{language}_{region}")).or_else(|| usual(region)).or_else(|| usual("001"));
        letter.and_then(HourCycle::of_letter).unwrap_or(HourCycle::H23)
    }

    /// The one that `hour12` chooses for a locale.
    #[must_use]
    pub fn of_twelve(is_twelve: bool, usual: HourCycle, region: &str) -> HourCycle {
        match usual {
            _ if !is_twelve => HourCycle::H23,
            HourCycle::H11 | HourCycle::H12 => usual,
            _ if region == "JP" => HourCycle::H11,
            _ => HourCycle::H12,
        }
    }
}

fn number(letter: char, digits: Option<Digits>) -> String {
    let count = digits.map_or(0, |digits| if digits == Digits::Two { 2 } else { 1 });
    std::iter::repeat_n(letter, count).collect()
}

fn text(letter: char, width: Option<Width>, short: usize) -> String {
    let count = width.map_or(0, |width| match width {
        Width::Short => short,
        Width::Long => 4,
        Width::Narrow => 5,
    });
    std::iter::repeat_n(letter, count).collect()
}

impl Fields {
    /// The letters of the fields, with the hours of `hours`.
    fn skeleton(&self, hours: HourCycle) -> String {
        let month = match self.month {
            Some(Month::Number(digits)) => number('M', Some(digits)),
            Some(Month::Name(width)) => text('M', Some(width), 3),
            None => String::new(),
        };
        let zone = match self.zone {
            None => "",
            Some(ZoneName::Short) => "z",
            Some(ZoneName::Long) => "zzzz",
            Some(ZoneName::ShortOffset) => "O",
            Some(ZoneName::LongOffset) => "OOOO",
            Some(ZoneName::ShortGeneric) => "v",
            Some(ZoneName::LongGeneric) => "vvvv",
        };
        [
            &text('E', self.weekday, 3),
            &text('G', self.era, 3),
            &number('y', self.year),
            &month,
            &number('d', self.day),
            &text('B', self.day_period, 1),
            &number(hours.letter(), self.hour),
            &number('m', self.minute),
            &number('s', self.second),
            &"S".repeat(self.fraction),
            zone,
        ]
        .concat()
    }
}

/// A pattern, with the numbering systems that the fields of its date and those of its time have in place of the one of
/// the locale.
#[derive(Clone, Debug)]
pub(super) struct Chosen<'a> {
    pub(super) items: Vec<Item>,
    pub(super) of_date: Option<&'a str>,
    pub(super) of_time: Option<&'a str>,
}

/// `pattern` with the hours of `hours`, and a space between a day and an hour that follows it.
fn with_hours(pattern: &str, hours: HourCycle) -> Vec<Item> {
    let mut changed: Vec<Item> = Vec::new();
    for item in items(pattern) {
        match item {
            Item::Field(letter, count) if HourCycle::of_letter(letter).is_some() => {
                if matches!(changed.last(), Some(Item::Field('d', _))) {
                    changed.push(Item::Literal(" ".to_owned()));
                }
                changed.push(Item::Field(hours.letter(), count));
            }
            other => changed.push(other),
        }
    }
    changed
}

/// The skeleton of a pattern with other hours.
fn skeleton_with_hours(pattern: &str, hours: HourCycle) -> String {
    let mut skeleton = String::new();
    for item in items(pattern) {
        match item {
            Item::Field('a' | 'b' | 'B', _) | Item::Literal(_) => {}
            Item::Field(letter, count) => {
                let letter = if HourCycle::of_letter(letter).is_some() { hours.letter() } else { letter };
                skeleton.extend(std::iter::repeat_n(letter, count));
            }
        }
    }
    skeleton
}

/// The pattern of a calendar of CLDR for what is `shown`.
pub(super) fn chosen<'a>(
    bundles: &Bundles<'a>,
    (locale, table): (&str, &str),
    decimal: &str,
    hours: HourCycle,
    shown: &Shown,
) -> Chosen<'a> {
    let texts = bundles.open("locales", locale);
    let patterns = || Patterns::new(&texts, table, decimal);
    let (date, time) = match shown {
        Shown::Fields(fields) => {
            let pattern = patterns().best(&fields.skeleton(hours), Hours::AsAsked);
            return Chosen { items: with_hours(&pattern, hours), of_date: None, of_time: None };
        }
        Shown::Styles { date, time } => (date, time),
    };
    let path = format!("calendar/{table}");
    let date = date.map(|date| (date as usize, standard(&texts, &path, date as usize + 4)));
    let time = time.map(|time| standard(&texts, &path, time as usize));
    let pattern = match (date, time) {
        (Some((length, (date, _))), Some((time, _))) => {
            joint(&texts, table, length).replace("{1}", date).replace("{0}", time)
        }
        (Some((_, (pattern, _))), None) | (None, Some((pattern, _))) => pattern.to_owned(),
        (None, None) => String::new(),
    };
    let own_hours = items(&pattern).iter().find_map(|item| match item {
        Item::Field(letter, _) => HourCycle::of_letter(*letter),
        Item::Literal(_) => None,
    });
    if own_hours.is_some_and(|own| own != hours) {
        let pattern = patterns().best(&skeleton_with_hours(&pattern, hours), Hours::AsAsked);
        return Chosen { items: with_hours(&pattern, hours), of_date: None, of_time: None };
    }
    Chosen {
        items: items(&pattern),
        of_date: date.and_then(|(_, (_, numbering))| numbering),
        of_time: time.and_then(|(_, numbering)| numbering),
    }
}
