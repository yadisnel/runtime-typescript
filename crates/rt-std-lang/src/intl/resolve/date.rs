//! The options of `Intl.DateTimeFormat`.

use rt_cldr::Bundles;
use rt_tz::Zone;

use super::locale::{Found, LATIN, Locales, bundle_of, numbering};
use super::{InvalidOptions, Options, meant, names};
use crate::intl::dates::calendar::Calendar;
use crate::intl::dates::{
    DateOptions, DateTimeFormat, Digits, Fields, HourCycle, Length, Month, Shown, TimeZone, ZoneName, primary_zone,
};
use crate::intl::list::Width;
use crate::intl::tag::region_of;

/// What a formatter writes when it is not asked for any field, and what it can be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// `new Intl.DateTimeFormat`: anything, a date if nothing is asked for.
    Any,
    /// `toLocaleString`: anything, the date and the time.
    All,
    /// `toLocaleDateString`.
    Date,
    /// `toLocaleTimeString`.
    Time,
}

const NUMERIC: &str = "numeric";
const TWO: &str = "2-digit";
const LONG: &str = "long";
const SHORT: &str = "short";
const NARROW: &str = "narrow";
const HOUR_CYCLE: &str = "hourCycle";
const HOUR12: &str = "hour12";
const FRACTION: &str = "fractionalSecondDigits";
const ZONE_NAME: &str = "timeZoneName";
/// The booleans of a program.
const IS_TRUE: &str = "!true";
/// The most minutes of an offset, `+23:59`.
const MINUTES_PER_HOUR: i32 = 60;

const WIDTHS: [(&str, Width); 3] = [(NARROW, Width::Narrow), (SHORT, Width::Short), (LONG, Width::Long)];
const DIGITS: [(&str, Digits); 2] = [(TWO, Digits::Two), (NUMERIC, Digits::Numeric)];
const MONTHS: [(&str, Month); 5] = [
    (TWO, Month::Number(Digits::Two)),
    (NUMERIC, Month::Number(Digits::Numeric)),
    (NARROW, Month::Name(Width::Narrow)),
    (SHORT, Month::Name(Width::Short)),
    (LONG, Month::Name(Width::Long)),
];
const ZONE_NAMES: [(&str, ZoneName); 6] = [
    (SHORT, ZoneName::Short),
    (LONG, ZoneName::Long),
    ("shortOffset", ZoneName::ShortOffset),
    ("longOffset", ZoneName::LongOffset),
    ("shortGeneric", ZoneName::ShortGeneric),
    ("longGeneric", ZoneName::LongGeneric),
];
const LENGTHS: [(&str, Length); 4] =
    [("full", Length::Full), (LONG, Length::Long), ("medium", Length::Medium), (SHORT, Length::Short)];
/// The fields of a date and those of a time, in the order in which they are read.
const DATE_FIELDS: [&str; 4] = ["weekday", "year", "month", "day"];
const TIME_FIELDS: [&str; 5] = ["dayPeriod", "hour", "minute", "second", FRACTION];

/// The fields that `asked` has, checked.
fn fields(asked: &Options) -> Result<Options, InvalidOptions> {
    let (widths, digits) = (names(&WIDTHS), names(&DIGITS));
    let mut fields = Options::default();
    let all: [(&str, &[&str]); 9] = [
        ("weekday", &widths),
        ("era", &widths),
        ("year", &digits),
        ("month", &names(&MONTHS)),
        ("day", &digits),
        ("dayPeriod", &widths),
        ("hour", &digits),
        ("minute", &digits),
        ("second", &digits),
    ];
    for (name, values) in all {
        fields.put_some(name, asked.one_of(name, values)?);
    }
    fields.put_some(FRACTION, asked.between(FRACTION, 1, 3)?);
    fields.put_some(ZONE_NAME, asked.one_of(ZONE_NAME, &names(&ZONE_NAMES))?);
    Ok(fields)
}

fn numeric(names: [&str; 3]) -> Options {
    Options(names.map(|name| (name.to_owned(), NUMERIC.to_owned())).to_vec())
}

/// Adds what a formatter writes when nothing of its purpose is asked for.
fn with_usual(fields: &mut Options, purpose: Purpose) {
    let (needs_date, needs_time) = (purpose != Purpose::Time, purpose != Purpose::Date);
    let has = |names: &[&str]| names.iter().any(|name| fields.get(name).is_some());
    if (needs_date && has(&DATE_FIELDS)) || (needs_time && has(&TIME_FIELDS)) {
        return;
    }
    if needs_date {
        fields.extend(numeric(["year", "month", "day"]));
    }
    if matches!(purpose, Purpose::All | Purpose::Time) {
        fields.extend(numeric(["hour", "minute", "second"]));
    }
}

/// The minutes of an offset such as `+05:30`, `-0330` or `+05`.
fn offset(text: &str) -> Option<i32> {
    let (sign, rest) = text.split_at_checked(1).filter(|(sign, _)| matches!(*sign, "+" | "-"))?;
    let (hours, minutes) = match rest.len() {
        2 => (rest, "00"),
        4 => rest.split_at_checked(2)?,
        _ => rest.split_once(':')?,
    };
    let two_digits = |text: &str, most: i32| {
        let is_right = text.len() == 2 && text.bytes().all(|b| b.is_ascii_digit());
        text.parse::<i32>().ok().filter(|number| is_right && *number <= most)
    };
    let minutes = two_digits(hours, 23)? * MINUTES_PER_HOUR + two_digits(minutes, MINUTES_PER_HOUR - 1)?;
    Some(if sign == "-" { -minutes } else { minutes })
}

/// The name of a time zone as `resolvedOptions` gives it.
fn zone_name(bundles: &Bundles<'_>, asked: &str) -> Result<String, InvalidOptions> {
    if let Some(minutes) = offset(asked) {
        let sign = if minutes < 0 { '-' } else { '+' };
        let minutes = minutes.abs();
        return Ok(format!("{sign}{:02}:{:02}", minutes / MINUTES_PER_HOUR, minutes % MINUTES_PER_HOUR));
    }
    let known = rt_tz::names().find(|name| name.eq_ignore_ascii_case(asked));
    known
        .map(|name| primary_zone(bundles, name))
        .ok_or_else(|| InvalidOptions::Range(format!("Invalid time zone specified: {asked}")))
}

/// The usual calendar of a region.
fn usual_calendar(bundles: &Bundles<'_>, region: &str) -> Calendar {
    let preferred = || {
        let regions = bundles.supplemental("supplementalData")?.get("calendarPreferenceData")?.as_table()?;
        Calendar::of_table(regions.get(region)?.as_array()?.iter().next()?.as_str()?)
    };
    preferred().unwrap_or(Calendar::Gregory)
}

/// The hours of a formatter: those of `hour12`, of `hourCycle`, of the tag, or the usual ones.
fn hours(bundles: &Bundles<'_>, found: &mut Found, asked: &Options, region: &str) -> Result<HourCycle, InvalidOptions> {
    let option = asked.one_of(HOUR_CYCLE, &["h11", "h12", "h23", "h24"])?;
    let usual = || HourCycle::usual(bundles, &found.bundle(), region);
    if let Some(hour12) = asked.get(HOUR12) {
        // Only a tag that says Japan has its hours from 0 to 11.
        let bundle = found.bundle();
        let said = bundle.split('_').skip(1).last().unwrap_or_default();
        return Ok(HourCycle::of_twelve(hour12 == IS_TRUE, usual(), said));
    }
    let usual = usual();
    let own = found.key(bundles, "hc", option.map(str::to_owned), |name| HourCycle::named(name).is_some());
    Ok(own.and_then(|name| HourCycle::named(&name)).unwrap_or(usual))
}

/// The options of a formatter of dates, completed. `usual_zone` is the time zone of the system. The fields are those
/// that were asked for: [`date_resolved`] says which ones are written.
///
/// # Errors
///
/// When an option has a value that it does not take, or cannot go with another one.
pub fn date_options(
    bundles: &Bundles<'_>,
    locales: &Locales<'_>,
    asked: &Options,
    purpose: Purpose,
    usual_zone: &str,
) -> Result<Options, InvalidOptions> {
    asked.matcher()?;
    let mut found = Found::new(bundles, locales);
    let region = region_of(bundles, &found.bundle());
    let calendar = asked.type_name("calendar")?;
    let system = asked.type_name("numberingSystem")?;
    let calendar = found.key(bundles, "ca", calendar, |name| Calendar::named(name).is_some());
    let calendar = calendar.and_then(|name| Calendar::named(&name)).unwrap_or_else(|| usual_calendar(bundles, &region));
    let hours = hours(bundles, &mut found, asked, &region)?;
    let system = numbering(bundles, &mut found, system);
    let zone = zone_name(bundles, asked.get("timeZone").unwrap_or(usual_zone))?;
    let mut fields = fields(asked)?;
    asked.one_of("formatMatcher", &["basic", "best fit"])?;
    let date = asked.one_of("dateStyle", &names(&LENGTHS))?;
    let time = asked.one_of("timeStyle", &names(&LENGTHS))?;
    if date.is_none() && time.is_none() {
        with_usual(&mut fields, purpose);
    } else {
        let wrong = match purpose {
            _ if !fields.is_empty() => Some("the fields of a date with dateStyle or timeStyle"),
            Purpose::Date if time.is_some() => Some("timeStyle in the text of a date"),
            Purpose::Time if date.is_some() => Some("dateStyle in the text of a time"),
            _ => None,
        };
        if let Some(wrong) = wrong {
            return Err(InvalidOptions::Type(format!("Invalid option: {wrong}.")));
        }
    }
    let mut resolved = Options::default();
    resolved.put("locale", found.tag());
    resolved.put("calendar", calendar.name());
    resolved.put("numberingSystem", system);
    resolved.put("timeZone", zone);
    resolved.put(HOUR_CYCLE, hours.name());
    resolved.extend(fields);
    resolved.put_some("dateStyle", date);
    resolved.put_some("timeStyle", time);
    Ok(resolved)
}

/// The formatter of dates with the options that [`date_options`] resolved.
#[must_use]
pub fn date_format<'a>(bundles: &Bundles<'a>, options: &Options) -> DateTimeFormat<'a> {
    let zone = options.get("timeZone").unwrap_or_default();
    let fixed = || TimeZone::Fixed(offset(zone).unwrap_or_default());
    let date = meant(&LENGTHS, options, "dateStyle");
    let time = meant(&LENGTHS, options, "timeStyle");
    let shown = if date.is_none() && time.is_none() {
        Shown::Fields(Fields {
            weekday: meant(&WIDTHS, options, "weekday"),
            era: meant(&WIDTHS, options, "era"),
            year: meant(&DIGITS, options, "year"),
            month: meant(&MONTHS, options, "month"),
            day: meant(&DIGITS, options, "day"),
            day_period: meant(&WIDTHS, options, "dayPeriod"),
            hour: meant(&DIGITS, options, "hour"),
            minute: meant(&DIGITS, options, "minute"),
            second: meant(&DIGITS, options, "second"),
            fraction: options.number(FRACTION),
            zone: meant(&ZONE_NAMES, options, ZONE_NAME),
        })
    } else {
        Shown::Styles { date, time }
    };
    let own = DateOptions {
        numbering: options.get("numberingSystem").unwrap_or(LATIN),
        calendar: options.get("calendar").and_then(Calendar::named).unwrap_or(Calendar::Gregory),
        hours: options.get(HOUR_CYCLE).and_then(HourCycle::named).unwrap_or(HourCycle::H23),
        shown,
        zone: Zone::named(zone).map_or_else(fixed, TimeZone::Named),
    };
    DateTimeFormat::new(bundles, &bundle_of(options.get("locale").unwrap_or_default()), &own)
}

/// The option that a field of a pattern is the answer to.
fn field(letter: char, count: usize) -> Option<(&'static str, &'static str)> {
    let width = || match count {
        5.. => NARROW,
        4 => LONG,
        _ => SHORT,
    };
    let digits = || if count == 2 { TWO } else { NUMERIC };
    Some(match letter {
        'E' | 'c' => ("weekday", width()),
        'G' => ("era", width()),
        'y' => ("year", digits()),
        // The year of the Chinese calendars is written whole.
        'r' | 'U' => ("year", NUMERIC),
        'M' | 'L' => ("month", if count > 2 { width() } else { digits() }),
        'd' => ("day", digits()),
        'b' | 'B' => ("dayPeriod", width()),
        'h' | 'H' | 'k' | 'K' => ("hour", digits()),
        'm' => ("minute", digits()),
        's' => ("second", digits()),
        'z' => (ZONE_NAME, if count > 3 { LONG } else { SHORT }),
        'O' => (ZONE_NAME, if count > 3 { "longOffset" } else { "shortOffset" }),
        'v' => (ZONE_NAME, if count > 3 { "longGeneric" } else { "shortGeneric" }),
        _ => return None,
    })
}

/// `resolvedOptions` of a formatter: `options` with the fields that its pattern has.
#[must_use]
pub fn date_resolved(options: &Options, format: &DateTimeFormat<'_>) -> Options {
    let mut written = Options::default();
    let mut fraction = 0;
    for (letter, count) in format.letters() {
        if letter == 'S' {
            fraction = count;
        }
        if let Some((name, value)) = field(letter, count) {
            written.put(name, value);
        }
    }
    let mut resolved = Options::default();
    let mut copy = |from: &Options, names: &[&str]| {
        for name in names {
            resolved.put_some(name, from.get(name));
        }
    };
    copy(options, &["locale", "calendar", "numberingSystem", "timeZone"]);
    let hours = options.get(HOUR_CYCLE).filter(|_| written.get("hour").is_some());
    if let Some(hours) = hours {
        written.put(HOUR_CYCLE, hours);
        written.put(HOUR12, matches!(hours, "h11" | "h12"));
    }
    if fraction > 0 {
        written.put(FRACTION, fraction);
    }
    copy(&written, &[HOUR_CYCLE, HOUR12]);
    let styles = ["dateStyle", "timeStyle"];
    if styles.iter().all(|style| options.get(style).is_none()) {
        copy(&written, &["weekday", "era", "year", "month", "day"]);
        copy(&written, &TIME_FIELDS);
        copy(&written, &[ZONE_NAME]);
    }
    copy(options, &styles);
    resolved
}
