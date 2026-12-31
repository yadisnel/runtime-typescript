//! The native part of `rt:time`.

use rt_std_time::duration::{DurationError, parse};
use rt_std_time::names;
use rt_std_time::zones::{NEVER, NO_SCHEDULE, Zones};

const SECOND: i64 = 1_000_000_000;

#[test]
fn a_duration_has_the_short_form_or_that_of_iso_8601() {
    let right = [
        ("90s", 90 * SECOND),
        ("1h30m", 5400 * SECOND),
        ("250ms", 250_000_000),
        ("1.5h", 5400 * SECOND),
        ("1d2h3m4s5ms6us7ns", 93_784_005_006_007),
        ("3\u{b5}s", 3000),
        ("-10m", -600 * SECOND),
        ("+0s", 0),
        ("0.0000000019s", 1),
        ("PT1H30M", 5400 * SECOND),
        ("P1W2D", 9 * 86_400 * SECOND),
        ("P1DT12H", 129_600 * SECOND),
        ("-PT0,5S", -500_000_000),
        ("P1.5D", 129_600 * SECOND),
        ("9223372036854ms", 9_223_372_036_854_000_000),
    ];
    for (text, nanos) in right {
        assert_eq!(parse(text), Ok(nanos), "{text}");
    }
}

#[test]
fn another_text_is_no_duration() {
    let wrong = [
        "",
        "-",
        "10",
        "m",
        "1 h",
        "1h 30m",
        "30m1h",
        "1h1h",
        "1.5h30m",
        "1.h",
        ".5h",
        "1x",
        "1H",
        "P",
        "PT",
        "P1DT",
        "P1H",
        "PT1D",
        "P1Y",
        "P1.5DT1H",
        "PT1H30",
        "pt1h",
        "--1s",
        "1234567890123456789ns",
        "\u{b5}",
        "1\u{b5}",
    ];
    for text in wrong {
        assert_eq!(parse(text), Err(DurationError::Syntax), "{text}");
    }
    for text in ["106752d", "-999999999999999999d", "P99999W"] {
        assert_eq!(parse(text), Err(DurationError::Range), "{text}");
    }
}

#[test]
fn the_names_are_those_of_the_nearest_locale() {
    let cases = [
        ("en", 11, "December"),
        ("es", 11, "diciembre"),
        ("es-MX", 11, "diciembre"),
        ("ru", 11, "\u{434}\u{435}\u{43a}\u{430}\u{431}\u{440}\u{44f}"),
        ("en", 12, "Mon"),
        ("es", 18, "dom"),
        ("en-GB-u-ca-buddhist", 0, "January"),
        ("en-ZZ", 18, "Sun"),
        ("zh-Hant-TW", 0, "1\u{6708}"),
        ("qqq", 0, "M01"),
        ("en", 19, ""),
    ];
    for (tag, place, name) in cases {
        assert_eq!(names::name(tag, place), name, "{tag} {place}");
    }
}

#[test]
fn a_zone_is_its_place_in_the_database() {
    assert!(Zones::open(b"other").is_none());
    let zones = Zones::open(rt_tz::pack(&["UTC", "Europe/Madrid", "Asia/Tokyo"]).unwrap().leak()).unwrap();
    assert_eq!((zones.count(), zones.find("Europe/Nowhere"), zones.find("Europe/Paris")), (3, None, None));
    let madrid = zones.find("Europe/Madrid").unwrap();
    assert_eq!((zones.find("europe/MADRID"), zones.find("europe/madri")), (Some(madrid), None));
    assert_eq!(zones.name(madrid), "Europe/Madrid");
    assert_eq!([0, 1_800_000_000, 1_814_400_000].map(|second| zones.offset(madrid, second)), [3600, 3600, 7200]);
    // 2026-03-29T02:30, which the clocks jump over.
    let change = 1_774_746_000;
    assert_eq!(zones.next(madrid, change - 1), change);
    assert_eq!(zones.instant(madrid, change + 5400), change + 1800);
    assert_eq!(zones.cron(madrid, "0 3 * * *", change), change + 86_400);
    assert_eq!(zones.cron(madrid, "0 0 30 2 *", change), NEVER);
    assert_eq!(zones.cron(madrid, "0 3 * *", change), NO_SCHEDULE);
    let utc = zones.find("UTC").unwrap();
    assert_eq!(zones.next(utc, 0), NEVER);
}
