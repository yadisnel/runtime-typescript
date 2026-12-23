//! `Date` against what Node gives, in `date/node.tsv`, which `date/cases.mjs` writes.

use rt_std_lang::date::{offset, offset_of_local, parse, zone, zone_name};
use rt_tz::Zone;

const NODE: &str = include_str!("date/node.tsv");

/// The fields of the rows of a kind.
fn rows(kind: &str) -> Vec<Vec<&'static str>> {
    let rows = NODE.lines().map(|line| line.split('\t').collect::<Vec<_>>());
    let rows: Vec<_> = rows.filter(|row| row[0] == kind).collect();
    assert!(!rows.is_empty(), "{kind}");
    rows
}

fn whole(field: &str) -> i64 {
    field.parse().expect("a whole number")
}

/// The first and the last instants of the year in which every zone is compared.
const YEAR: std::ops::Range<i64> = 1_704_067_200_000..1_735_689_600_000;

/// A zone without a name that changed its offset in 2025: Node names the one of today at every instant.
const CHANGED: &str = "America/Coyhaique";

#[test]
fn each_zone_has_its_offset_and_its_name() {
    let mut wrong = Vec::new();
    for row in rows("zone") {
        let (own, time) = (zone(Some(row[1])), whole(row[2]));
        if (own.name(), offset(&own, time)) != (row[1], whole(row[3])) {
            wrong.push(format!("{row:?}: {}", offset(&own, time)));
        }
        let name = if (row[1], row[3]) == (CHANGED, "-14400000") { "GMT-04:00" } else { row[4] };
        if YEAR.contains(&time) && zone_name(&own, time) != name {
            wrong.push(format!("{row:?}: {}", zone_name(&own, time)));
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_local_time_has_its_instant() {
    for row in rows("utc") {
        let local = whole(row[2]);
        assert_eq!(local - offset_of_local(&zone(Some(row[1])), local), whole(row[3]), "{row:?}");
    }
}

#[test]
fn the_formats_of_the_standard_are_read() {
    for row in rows("parse") {
        let text = row[2].trim_matches('"');
        assert_eq!(parse(text, &zone(Some(row[1]))).to_string(), row[3], "{text}");
    }
    // The text that `toUTCString` gives for a year before the first one, which Node does not read.
    assert_eq!(parse("Fri, 01 Jan -0001 00:00:00 GMT", &zone(None)).to_string(), "-62198755200000");
}

#[test]
fn any_other_text_is_not_a_date() {
    let texts = [
        "",
        " ",
        "x",
        "197",
        "19700",
        "1970-1",
        "1970-13",
        "1970-00",
        "1970-01-00",
        "1970-01-32",
        "2023-02-29",
        "1900-02-29",
        "1970-01-01 ",
        " 1970-01-01",
        "1970-01-01T",
        "1970-01-01T00",
        "1970-01-01T25:00",
        "1970-01-01Z",
        "1970-01-01T00:60",
        "1970-01-01T00:00:60",
        "1970-01-01T24:01",
        "1970-01-01T24:00:00.001",
        "1970-01-01T00:00:00.",
        "1970-01-01T00:00z",
        "1970-01-01t00:00",
        "1970-01-01T00:00+0100",
        "1970-01-01T00:00+24:00",
        "-000000-01-01",
        "+1970-01-01",
        "1970-01-01T00:00:00.000Zx",
        "Thu Jan 01 1970",
        "Thu Jan 01 1970 00:00:00",
        "Thu Jan 1 1970 00:00:00 GMT+0000",
        "Thu Jan 01 1970 00:00:00 GMT+0000 (UTC",
        "Thu, 01 Jan 1970 00:00:00 UTC",
        "Thu, 31 Feb 1970 00:00:00 GMT",
        "Xxx, 01 Jan 1970 00:00:00 GMT",
        "1/2/2026",
        "2026-12-22T10:00\u{e9}",
    ];
    for text in texts {
        assert!(parse(text, &zone(None)).is_nan(), "{text}");
    }
}

#[test]
fn a_zone_that_does_not_exist_is_utc() {
    let names = [None, Some(""), Some("Nope/Nope"), Some("europe/madrid"), Some(":UTC")];
    assert!(names.into_iter().all(|name| zone(name).name() == "UTC"));
    assert_eq!(zone(Some(":Europe/Madrid")).name(), "Europe/Madrid");
}

#[test]
fn every_instant_of_a_date_has_an_offset() {
    for name in rt_tz::names() {
        let own = Zone::named(name).expect(name);
        for time in [i64::MIN, -8_640_000_000_000_000, 8_640_000_000_000_000, i64::MAX] {
            assert!(offset(&own, time).abs() < 86_400_000, "{name}");
            assert!(offset_of_local(&own, time).abs() < 86_400_000, "{name}");
        }
    }
}
