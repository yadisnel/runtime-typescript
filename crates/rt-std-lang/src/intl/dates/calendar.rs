//! The calendars: what each one calls a day, counted from 1970-01-01.

use super::moon;
use super::umalqura;

/// The calendars of CLDR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Calendar {
    /// `gregory`, also before 1582.
    Gregory,
    /// `iso8601`.
    Iso8601,
    /// `buddhist`.
    Buddhist,
    /// `roc`.
    Roc,
    /// `japanese`.
    Japanese,
    /// `coptic`.
    Coptic,
    /// `ethiopic`.
    Ethiopic,
    /// `ethioaa`.
    EthiopicAmeteAlem,
    /// `hebrew`.
    Hebrew,
    /// `indian`.
    Indian,
    /// `islamic-civil`.
    IslamicCivil,
    /// `islamic-tbla`.
    IslamicTabular,
    /// `islamic-umalqura`.
    IslamicUmalqura,
    /// `persian`.
    Persian,
    /// `chinese`.
    Chinese,
    /// `dangi`.
    Dangi,
}

/// Each calendar with its name in BCP 47 and the one of its table in CLDR.
const NAMES: [(Calendar, &str, &str); 16] = [
    (Calendar::Buddhist, "buddhist", "buddhist"),
    (Calendar::Chinese, "chinese", "chinese"),
    (Calendar::Coptic, "coptic", "coptic"),
    (Calendar::Dangi, "dangi", "dangi"),
    (Calendar::EthiopicAmeteAlem, "ethioaa", "ethiopic-amete-alem"),
    (Calendar::Ethiopic, "ethiopic", "ethiopic"),
    (Calendar::Gregory, "gregory", "gregorian"),
    (Calendar::Hebrew, "hebrew", "hebrew"),
    (Calendar::Indian, "indian", "indian"),
    (Calendar::IslamicCivil, "islamic-civil", "islamic-civil"),
    (Calendar::IslamicTabular, "islamic-tbla", "islamic-tbla"),
    (Calendar::IslamicUmalqura, "islamic-umalqura", "islamic-umalqura"),
    (Calendar::Iso8601, "iso8601", "iso8601"),
    (Calendar::Japanese, "japanese", "japanese"),
    (Calendar::Persian, "persian", "persian"),
    (Calendar::Roc, "roc", "roc"),
];

/// What a calendar calls a day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Day {
    /// The place of the era in the names of CLDR.
    pub era: usize,
    /// The year of the era.
    pub year: i64,
    /// The Gregorian year that most of the year is in, for the calendars without eras; the year otherwise.
    pub related_year: i64,
    /// The place of the year in the cycle of 60, from 0.
    pub cyclic: usize,
    /// The place of the month in the names of CLDR.
    pub month: usize,
    /// Whether the month repeats the one before.
    pub is_leap_month: bool,
    /// Whether the year has a month more than others.
    pub is_leap_year: bool,
    /// The day of the month, from 1.
    pub day: i64,
}

/// The days of 400 Gregorian years, which repeat.
const GREGORIAN_CYCLE: i64 = 146_097;
/// 0000-03-01.
const MARCH_OF_YEAR_0: i64 = -719_468;
/// The first days of the calendars, counted from 1970-01-01.
const COPTIC_FIRST: i64 = -615_558;
const ETHIOPIC_FIRST: i64 = -716_367;
const HEBREW_FIRST: i64 = -2_092_590;
const ISLAMIC_CIVIL_FIRST: i64 = -492_148;
const PERSIAN_FIRST: i64 = -492_268;
/// The years of the Amete Alem era before the Incarnation.
const AMETE_ALEM: i64 = 5_500;
/// The years before the first of the calendars that count as the Gregorian one.
const BUDDHIST_YEARS: i64 = 543;
const ROC_YEARS: i64 = 1_911;
const SAKA_YEARS: i64 = 78;
/// The first day of the Saka year is this one of the Gregorian year, from 0.
const SAKA_START: i64 = 80;

/// The Persian years that the rule of 33 years calls leap and the equinox does not: the next one is.
const LATE_PERSIAN_LEAPS: [i64; 78] = [
    1502, 1601, 1634, 1667, 1700, 1733, 1766, 1799, 1832, 1865, 1898, 1931, 1964, 1997, 2030, 2059, 2063, 2096, 2129,
    2158, 2162, 2191, 2195, 2224, 2228, 2257, 2261, 2290, 2294, 2323, 2327, 2356, 2360, 2389, 2393, 2422, 2426, 2455,
    2459, 2488, 2492, 2521, 2525, 2554, 2558, 2587, 2591, 2620, 2624, 2653, 2657, 2686, 2690, 2719, 2723, 2748, 2752,
    2756, 2781, 2785, 2789, 2818, 2822, 2847, 2851, 2855, 2880, 2884, 2888, 2913, 2917, 2921, 2946, 2950, 2954, 2979,
    2983, 2987,
];

/// The year, the month from 1 and the day of the Gregorian calendar.
#[must_use]
pub fn gregorian(day: i64) -> (i64, i64, i64) {
    let from_march = day - MARCH_OF_YEAR_0;
    let cycle = from_march.div_euclid(GREGORIAN_CYCLE);
    let of_cycle = from_march.rem_euclid(GREGORIAN_CYCLE);
    let year = (of_cycle - of_cycle / 1_460 + of_cycle / 36_524 - of_cycle / 146_096) / 365;
    let of_year = of_cycle - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let of_month = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + cycle * 400 + i64::from(month <= 2), month, of_month)
}

/// The first of January of a Gregorian year.
pub(super) fn start_of_gregorian(year: i64) -> i64 {
    let before = year - 1;
    365 * before + before.div_euclid(4) - before.div_euclid(100) + before.div_euclid(400) - 719_162
}

/// A day of the Gregorian calendar, with the month and the day from 1.
pub(super) fn day_of_gregorian(year: i64, month: i64, day: i64) -> i64 {
    // The months count from March, which leaves the leap day at the end.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    MARCH_OF_YEAR_0 + days + (153 * month + 2) / 5 + day - 1
}

fn is_gregorian_leap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

/// A place in an array, from a number that is one.
fn place(number: i64) -> usize {
    usize::try_from(number).unwrap_or_default()
}

/// A calendar with a single era.
fn simple(year: i64, month: i64, day: i64) -> Day {
    Day { year, related_year: year, month: place(month), day, ..Day::default() }
}

/// The year that starts at or before `day` and its first day; `about` is a guess and `start` gives the first day of a
/// year.
fn year_of(day: i64, about: i64, start: impl Fn(i64) -> i64) -> (i64, i64) {
    let mut year = about;
    while start(year) > day {
        year -= 1;
    }
    while start(year + 1) <= day {
        year += 1;
    }
    (year, start(year))
}

/// The Coptic year, month and day from the first day of the calendar: 12 months of 30 days and one of 5 or 6. The leap
/// years are the 3, the 7 and so on, so each four years end in one when they are counted from the 0.
fn of_thirty(from_first: i64) -> (i64, i64, i64) {
    let from_first = from_first + 365;
    let cycle = from_first.div_euclid(1_461);
    let of_cycle = from_first.rem_euclid(1_461);
    let year = if of_cycle == 1_460 { 3 } else { of_cycle / 365 };
    let of_year = if of_cycle == 1_460 { 365 } else { of_cycle % 365 };
    (4 * cycle + year, of_year / 30, of_year % 30 + 1)
}

fn coptic(day: i64) -> Day {
    let (year, month, of_month) = of_thirty(day - COPTIC_FIRST);
    let (era, of_era) = if year > 0 { (1, year) } else { (0, 1 - year) };
    Day { era, year: of_era, ..simple(year, month, of_month) }
}

fn ethiopic(day: i64, amete_alem: bool) -> Day {
    let (year, month, of_month) = of_thirty(day - ETHIOPIC_FIRST);
    let (era, of_era) = if year > 0 && !amete_alem { (1, year) } else { (0, year + AMETE_ALEM) };
    Day { era, year: of_era, ..simple(year, month, of_month) }
}

/// The first day of a Hebrew year.
fn hebrew_start(year: i64) -> i64 {
    // The parts of an hour, 1080, since the first new moon.
    let months = (235 * year - 234).div_euclid(19);
    let parts = 12_084 + 13_753 * months;
    let day = 29 * months + parts.div_euclid(25_920);
    // The year does not start on Sunday, Wednesday or Friday.
    let day = if (3 * (day + 1)).rem_euclid(7) < 3 { day + 1 } else { day };
    HEBREW_FIRST + day
}

/// The same, moved when the year before or after would have a length that no year has.
fn hebrew_new_year(year: i64) -> i64 {
    let [before, start, after] = [year - 1, year, year + 1].map(hebrew_start);
    let moved = if after - start == 356 { 2 } else { i64::from(start - before == 382) };
    start + moved
}

fn hebrew(day: i64) -> Day {
    let about = (day - HEBREW_FIRST) * 98_496 / 35_975_351 + 1;
    let (year, start) = year_of(day, about, hebrew_new_year);
    let length = hebrew_new_year(year + 1) - start;
    let is_leap = length > 360;
    let kind = length % 10;
    let mut left = day - start;
    let mut month = 0;
    // Adar I is at the place 5, which only a leap year has.
    let lengths = [30, 29 + i64::from(kind == 5), 30 - i64::from(kind == 3), 29, 30, 30, 29, 30, 29, 30, 29, 30, 29];
    for (at, length) in lengths.into_iter().enumerate() {
        if at == 5 && !is_leap {
            continue;
        }
        month = at;
        if left < length {
            break;
        }
        left -= length;
    }
    Day { month, is_leap_year: is_leap, ..simple(year, 0, left + 1) }
}

fn indian(day: i64) -> Day {
    let (gregorian_year, ..) = gregorian(day);
    let mut of_year = day - start_of_gregorian(gregorian_year);
    let mut year = gregorian_year - SAKA_YEARS;
    let first_month;
    if of_year < SAKA_START {
        year -= 1;
        first_month = 30 + i64::from(is_gregorian_leap(gregorian_year - 1));
        of_year += first_month + 31 * 5 + 30 * 3 + 10;
    } else {
        first_month = 30 + i64::from(is_gregorian_leap(gregorian_year));
        of_year -= SAKA_START;
    }
    if of_year < first_month {
        return simple(year, 0, of_year + 1);
    }
    let left = of_year - first_month;
    if left < 31 * 5 {
        return simple(year, left / 31 + 1, left % 31 + 1);
    }
    let left = left - 31 * 5;
    simple(year, left / 30 + 6, left % 30 + 1)
}

/// The first day of a year of the calendar of 30 years with 11 leap ones.
fn islamic_start(year: i64) -> i64 {
    (year - 1) * 354 + (3 + 11 * year).div_euclid(30)
}

/// An Islamic calendar by rule, with its first day.
fn islamic(day: i64, first: i64) -> Day {
    let from_first = day - first;
    let (year, start) = year_of(from_first, (30 * from_first + 10_646).div_euclid(10_631), islamic_start);
    let of_year = from_first - start;
    // The months have 30 and 29 days in turn, and the last one a day more in a leap year.
    let month = (2 * of_year / 59).min(11);
    islamic_day(year, month, of_year - (59 * month + 1) / 2 + 1)
}

/// The years before the first one are of another era and count from it.
fn islamic_day(year: i64, month: i64, day: i64) -> Day {
    let (era, of_era) = if year > 0 { (0, year) } else { (1, 1 - year) };
    Day { era, year: of_era, ..simple(year, month, day) }
}

fn islamic_umalqura(day: i64) -> Day {
    let mut left = day - umalqura::FIRST_DAY;
    if left < 0 {
        return islamic(day, ISLAMIC_CIVIL_FIRST);
    }
    for (year, months) in umalqura::YEARS.zip(umalqura::LONG_MONTHS) {
        for month in 0..12 {
            let length = 29 + i64::from(months >> month & 1);
            if left < length {
                return islamic_day(year, month, left + 1);
            }
            left -= length;
        }
    }
    islamic(day, ISLAMIC_CIVIL_FIRST)
}

fn persian(day: i64) -> Day {
    let start = |year: i64| {
        let is_late = LATE_PERSIAN_LEAPS.contains(&(year - 1));
        365 * (year - 1) + (8 * year + 21).div_euclid(33) - i64::from(is_late)
    };
    let from_first = day - PERSIAN_FIRST;
    let (year, start) = year_of(from_first, (33 * from_first + 3).div_euclid(12_053) + 1, start);
    let of_year = from_first - start;
    let (month, of_month) =
        if of_year < 31 * 6 { (of_year / 31, of_year % 31) } else { ((of_year - 6) / 30, (of_year - 6) % 30) };
    simple(year, month, of_month + 1)
}

/// The year `year` of the Gregorian calendar in one that only counts the years from another.
fn shifted(year: i64, month: i64, day: i64, first: i64) -> Day {
    let of_era = year - first;
    let (era, of_era) = if of_era > 0 { (1, of_era) } else { (0, 1 - of_era) };
    Day { era, year: of_era, related_year: year, ..simple(year, month - 1, day) }
}

/// The first days of the eras of Japan, in order.
fn japanese((year, month, day): (i64, i64, i64), eras: &[[i64; 3]]) -> Day {
    let era = eras.partition_point(|start| *start <= [year, month, day]).saturating_sub(1);
    let first = eras.get(era).map_or(1, |start| start[0]);
    Day { era, year: year - first + 1, ..simple(year, month - 1, day) }
}

impl Calendar {
    /// The calendar of a name of BCP 47 in its canonical form. The two that follow the sight of the moon, which no rule
    /// gives, are read as the one by rule and the one that Saudi Arabia publishes.
    #[must_use]
    pub fn named(name: &str) -> Option<Calendar> {
        match name {
            "islamic" => Some(Calendar::IslamicCivil),
            "islamic-rgsa" => Some(Calendar::IslamicUmalqura),
            _ => NAMES.iter().find(|named| named.1 == name).map(|named| named.0),
        }
    }

    /// The calendar of a table of CLDR.
    #[must_use]
    pub fn of_table(name: &str) -> Option<Calendar> {
        NAMES.iter().find(|named| named.2 == name).map_or_else(|| Calendar::named(name), |named| Some(named.0))
    }

    /// The names of all of them in BCP 47, in order.
    pub fn all() -> impl Iterator<Item = &'static str> {
        NAMES.iter().map(|named| named.1)
    }

    fn names(self) -> (&'static str, &'static str) {
        let named = NAMES.iter().find(|named| named.0 == self);
        named.map_or(("gregory", "gregorian"), |named| (named.1, named.2))
    }

    /// Its name in BCP 47.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.names().0
    }

    /// The name of its table in CLDR.
    #[must_use]
    pub fn table(self) -> &'static str {
        self.names().1
    }

    /// Whether its years have a name of the cycle of 60 and no era.
    #[must_use]
    pub fn is_lunisolar_of_east(self) -> bool {
        matches!(self, Calendar::Chinese | Calendar::Dangi)
    }

    /// What it calls the day `day`, counted from 1970-01-01. `eras` are the first days of those of Japan.
    #[must_use]
    pub fn day(self, day: i64, eras: &[[i64; 3]]) -> Day {
        let (year, month, of_month) = gregorian(day);
        match self {
            Calendar::Gregory | Calendar::Iso8601 => shifted(year, month, of_month, 0),
            Calendar::Buddhist => Day { year: year + BUDDHIST_YEARS, ..simple(year, month - 1, of_month) },
            Calendar::Roc => shifted(year, month, of_month, ROC_YEARS),
            Calendar::Japanese => japanese((year, month, of_month), eras),
            Calendar::Coptic => coptic(day),
            Calendar::Ethiopic => ethiopic(day, false),
            Calendar::EthiopicAmeteAlem => ethiopic(day, true),
            Calendar::Hebrew => hebrew(day),
            Calendar::Indian => indian(day),
            Calendar::IslamicCivil => islamic(day, ISLAMIC_CIVIL_FIRST),
            Calendar::IslamicTabular => islamic(day, ISLAMIC_CIVIL_FIRST - 1),
            Calendar::IslamicUmalqura => islamic_umalqura(day),
            Calendar::Persian => persian(day),
            Calendar::Chinese => moon::day(day, moon::Place::China),
            Calendar::Dangi => moon::day(day, moon::Place::Korea),
        }
    }
}
