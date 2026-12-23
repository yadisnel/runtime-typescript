//! What each calendar calls a day.

use rt_cldr::{BUNDLES, Bundles, Value};
use rt_std_lang::intl::dates::calendar::{Calendar, Day};
use rt_std_lang::intl::dates::japanese_eras;

/// The name of the month of `day` in English, or its number in the calendars of China and Korea.
fn month(bundles: &Bundles<'_>, calendar: Calendar, day: &Day) -> String {
    if calendar.is_lunisolar_of_east() {
        return format!("{}{}", day.month + 1, if day.is_leap_month { "bis" } else { "" });
    }
    let at = if calendar == Calendar::Hebrew && day.is_leap_year && day.month == 6 { 13 } else { day.month };
    let texts = bundles.open("locales", "en");
    let name = texts.str(&format!("calendar/{}/monthNames/format/wide/{at}", calendar.table()));
    name.expect("a name").to_owned()
}

fn era(bundles: &Bundles<'_>, calendar: Calendar, day: &Day) -> String {
    let texts = bundles.open("locales", "en");
    let table = calendar.table();
    let of = |place: &str| match texts.get(&format!("calendar/{table}/eras/{place}")) {
        Some(Value::Array(names)) => names.get(day.era).and_then(Value::as_str),
        Some(Value::Table(names)) => names.get(&day.era.to_string()).and_then(Value::as_str),
        _ => None,
    };
    of("abbreviated").unwrap_or_default().to_owned()
}

#[test]
fn the_days_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let eras = japanese_eras(&bundles);
    let mut wrong = Vec::new();
    for line in include_str!("calendars.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let calendar = Calendar::named(all[0]).unwrap();
        let day = calendar.day(all[1].parse().unwrap(), &eras);
        let is_eastern = calendar.is_lunisolar_of_east();
        let (era, year) =
            if is_eastern { (String::new(), day.related_year) } else { (era(&bundles, calendar, &day), day.year) };
        let given = format!("{era}\t{year}\t{}\t{}", month(&bundles, calendar, &day), day.day);
        if given != all[2..].join("\t") {
            wrong.push(format!("{line}\n    gives {given}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_months_of_china_that_icu_starts_on_another_day() {
    // The leap months of 1917, 1922 and 1987 and the new years of 1916, 1954, 2027 and 2030 of the published calendars.
    let cases = [
        (-19_277, 1917, 1, true, 1),
        (-17_357, 1922, 4, true, 1),
        (6_415, 1987, 5, true, 1),
        (-19_690, 1916, 0, false, 1),
        (-5_811, 1954, 0, false, 1),
        (20_855, 2027, 0, false, 1),
        (21_948, 2030, 0, false, 1),
    ];
    for (at, year, month, is_leap_month, day) in cases {
        let given = Calendar::Chinese.day(at, &[]);
        let given = (given.related_year, given.month, given.is_leap_month, given.day);
        assert_eq!(given, (year, month, is_leap_month, day), "{at}");
    }
}

#[test]
fn a_year_before_the_first_is_of_the_era_before() {
    let day = |calendar: Calendar| (calendar.day(-601_292, &[]).era, calendar.day(-601_292, &[]).year);
    assert_eq!(day(Calendar::IslamicCivil), (1, 308));
    assert_eq!(day(Calendar::Coptic), (1, 40));
    assert_eq!(day(Calendar::Gregory), (1, 323));
}

#[test]
fn each_calendar_has_one_name_in_each_table() {
    for name in Calendar::all() {
        let calendar = Calendar::named(name).unwrap();
        assert_eq!((calendar.name(), Calendar::of_table(calendar.table())), (name, Some(calendar)));
    }
    assert_eq!(Calendar::named("islamic"), Some(Calendar::IslamicCivil));
    assert_eq!(Calendar::named("islamic-rgsa"), Some(Calendar::IslamicUmalqura));
    assert_eq!(Calendar::named("generic"), None);
}
