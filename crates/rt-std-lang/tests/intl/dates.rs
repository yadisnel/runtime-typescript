//! `Intl.DateTimeFormat` writes the same as Node.

use rt_cldr::{BUNDLES, Bundles};
use rt_std_lang::intl::dates::calendar::Calendar;
use rt_std_lang::intl::dates::{
    DateOptions, DateTimeFormat, Digits, Fields, HourCycle, Length, Month, PartKind, Shown, TimeZone, ZoneName,
};
use rt_std_lang::intl::list::Width;
use rt_std_lang::intl::number::Source;
use rt_tz::Zone;

fn width(name: &str) -> Option<Width> {
    [("long", Width::Long), ("short", Width::Short), ("narrow", Width::Narrow)]
        .into_iter()
        .find_map(|(known, width)| (known == name).then_some(width))
}

fn digits(name: &str) -> Option<Digits> {
    [("numeric", Digits::Numeric), ("2-digit", Digits::Two)]
        .into_iter()
        .find_map(|(known, digits)| (known == name).then_some(digits))
}

fn length(name: &str) -> Option<Length> {
    [("full", Length::Full), ("long", Length::Long), ("medium", Length::Medium), ("short", Length::Short)]
        .into_iter()
        .find_map(|(known, length)| (known == name).then_some(length))
}

fn zone_name(name: &str) -> Option<ZoneName> {
    let all = [
        ("short", ZoneName::Short),
        ("long", ZoneName::Long),
        ("shortOffset", ZoneName::ShortOffset),
        ("longOffset", ZoneName::LongOffset),
        ("shortGeneric", ZoneName::ShortGeneric),
        ("longGeneric", ZoneName::LongGeneric),
    ];
    all.into_iter().find_map(|(known, zone)| (known == name).then_some(zone))
}

pub fn shown(text: &str) -> Shown {
    if let Some(styles) = text.strip_prefix("style ") {
        let (date, time) = styles.split_once(' ').unwrap();
        return Shown::Styles { date: length(date), time: length(time) };
    }
    let mut fields = Fields::default();
    for field in text.strip_prefix("fields ").unwrap().split(' ').filter(|field| !field.is_empty()) {
        let (name, value) = field.split_once('=').unwrap();
        match name {
            "weekday" => fields.weekday = width(value),
            "era" => fields.era = width(value),
            "year" => fields.year = digits(value),
            "month" => fields.month = width(value).map(Month::Name).or_else(|| digits(value).map(Month::Number)),
            "day" => fields.day = digits(value),
            "dayPeriod" => fields.day_period = width(value),
            "hour" => fields.hour = digits(value),
            "minute" => fields.minute = digits(value),
            "second" => fields.second = digits(value),
            "fractionalSecondDigits" => fields.fraction = value.parse().unwrap(),
            "timeZoneName" => fields.zone = zone_name(value),
            _ => panic!("the field {name}"),
        }
    }
    Shown::Fields(fields)
}

pub fn zone(name: &str) -> TimeZone {
    let Some((sign, rest)) = name.split_at_checked(1).filter(|(sign, _)| matches!(*sign, "+" | "-")) else {
        return TimeZone::Named(Zone::named(name).unwrap());
    };
    let (hours, minutes) = rest.split_once(':').unwrap();
    let minutes = hours.parse::<i32>().unwrap() * 60 + minutes.parse::<i32>().unwrap();
    TimeZone::Fixed(if sign == "-" { -minutes } else { minutes })
}

/// The formatter of the first columns of a line: the locale, the calendar, the numbering system, the hours, what is
/// written and the zone.
pub fn formatter<'a>(bundles: &Bundles<'a>, all: &[&str]) -> DateTimeFormat<'a> {
    let options = DateOptions {
        calendar: Calendar::named(all[1]).unwrap(),
        numbering: all[2],
        hours: HourCycle::named(all[3]).unwrap_or(HourCycle::H23),
        shown: shown(all[4]),
        zone: zone(all[5]),
    };
    DateTimeFormat::new(bundles, &all[0].replace('-', "_"), &options)
}

#[test]
fn the_parts_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("dates.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let parts = formatter(&bundles, &all).parts(all[6].parse().unwrap());
        let given = parts.iter().map(ToString::to_string).collect::<Vec<_>>().join("|");
        if given != all[7] {
            wrong.push(format!("{line}\n    gives\t{given}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_parts_of_the_ranges_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("ranges.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let parts = formatter(&bundles, &all).range_parts(all[6].parse().unwrap(), all[7].parse().unwrap());
        let sign = |source: Source| match source {
            Source::Shared => "",
            Source::Start => "<",
            Source::End => ">",
        };
        let given = parts.iter().map(|(source, part)| format!("{}{part}", sign(*source))).collect::<Vec<_>>().join("|");
        if given != all[8] {
            wrong.push(format!("{line}\n    gives\t{given}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// The text of each day of the usual long date in a calendar.
fn long(locale: &str, calendar: &str, days: impl Iterator<Item = i64>, kind: PartKind) -> Vec<String> {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let format = formatter(&bundles, &[locale, calendar, "latn", "h23", "style long -", "UTC"]);
    let of_kind = |day: i64| format.parts(day * 86_400_000).into_iter().find(|part| part.kind == kind);
    days.map(|day| of_kind(day).unwrap().text).collect()
}

#[test]
fn the_hebrew_years_are_written_with_letters() {
    let first = Calendar::Hebrew;
    for line in include_str!("hebrew.tsv").lines() {
        let (year, text) = line.split_once('\t').unwrap();
        let year: i64 = year.parse().unwrap();
        // The middle of the year, counted from the first one.
        let day = -2_092_591 + (year - 1) * 35_975_351 / 98_496 + 180;
        assert_eq!(first.day(day, &[]).year, year);
        assert_eq!(long("he", "hebrew", std::iter::once(day), PartKind::Year), [text], "{year}");
    }
}

#[test]
fn the_days_of_the_moon_are_written_in_chinese() {
    // The month 11 of 2020 started on December 15.
    let days = long("zh", "chinese", 18_611..18_611 + 30, PartKind::Day);
    let expected = "初一 初二 初三 初四 初五 初六 初七 初八 初九 初十 十一 十二 十三 十四 十五 十六 十七 十八 十九 二十 \
                    廿一 廿二 廿三 廿四 廿五 廿六 廿七 廿八 廿九 初一";
    assert_eq!(days.join(" "), expected);
}

#[test]
fn the_first_year_of_an_era_of_japan_has_a_name() {
    assert_eq!(long("ja", "japanese", [18_048, 18_300].into_iter(), PartKind::Year), ["元", "2"]);
}

#[test]
fn the_usual_hours_are_those_of_the_region() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let usual = |locale: &str, region: &str| HourCycle::usual(&bundles, locale, region);
    assert_eq!((usual("en", "US"), usual("en_GB", "GB")), (HourCycle::H12, HourCycle::H23));
    assert_eq!((usual("es", "ES"), usual("fr_CA", "CA")), (HourCycle::H23, HourCycle::H23));
    let twelve = |usual, region| HourCycle::of_twelve(true, usual, region);
    assert_eq!((twelve(HourCycle::H23, "ES"), twelve(HourCycle::H23, "JP")), (HourCycle::H12, HourCycle::H11));
    assert_eq!(HourCycle::of_twelve(false, HourCycle::H12, "US"), HourCycle::H23);
}
