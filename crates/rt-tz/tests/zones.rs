//! Offsets of zones of the pinned release: what each release changed, the history, the POSIX rules after the last
//! transition, and the nights when the clock changes.

use rt_tz::Zone;

/// Seconds since the epoch of `y-m-d h:00:00Z`.
fn at(y: i64, m: i64, d: i64, h: i64) -> i64 {
    let yy = if m <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    days * 86_400 + h * 3600
}

fn offset(zone: &str, secs: i64) -> i32 {
    Zone::named(zone).unwrap_or_else(|| panic!("{zone}")).at(secs).offset
}

#[test]
fn the_database_is_the_pinned_release() {
    assert_eq!(rt_tz::version(), "2026f");
    // 2024b: Paraguay stays at −03 from October 2024. 2025b: Coyhaique, at −03 from March 2025.
    assert_eq!(offset("America/Asuncion", at(2025, 7, 1, 12)), -3 * 3600);
    assert_eq!(offset("America/Coyhaique", at(2025, 7, 1, 12)), -3 * 3600);
    assert_eq!(offset("Asia/Almaty", at(2025, 7, 1, 12)), 5 * 3600);
    assert_eq!(offset("America/Ciudad_Juarez", at(2025, 7, 1, 12)), -6 * 3600);
    assert_eq!(offset("Europe/Brussels", at(1935, 6, 1, 12)), 3600);
    assert_eq!(offset("Europe/Madrid", at(1900, 6, 1, 12)), -(14 * 60 + 44));
    assert_eq!(offset("America/New_York", at(1800, 6, 1, 12)), -(4 * 3600 + 56 * 60 + 2));
    assert_eq!(offset("Asia/Kuala_Lumpur", at(1960, 6, 1, 12)), 7 * 3600 + 1800);
    assert_eq!(offset("Asia/Tehran", at(2026, 1, 1, 12)), 3 * 3600 + 1800);
    // Amsterdam is a link to Brussels, without the history of the file `backzone`.
    assert_eq!(offset("Europe/Amsterdam", at(1935, 6, 1, 12)), 3600);
}

#[test]
fn names_are_case_sensitive_and_include_the_legacy_ones() {
    assert!(Zone::named("europe/madrid").is_none());
    assert!(Zone::named("utc").is_none());
    assert_eq!(offset("US/Eastern", at(2025, 7, 1, 12)), -4 * 3600);
    assert_eq!(offset("EST5EDT", at(2025, 7, 1, 12)), -4 * 3600);
    assert_eq!(offset("Europe/Kiev", at(2025, 7, 1, 12)), 3 * 3600);
    assert_eq!(offset("Factory", at(2025, 7, 1, 12)), 0);
    assert_eq!(Zone::named("UTC").map(|z| z.name()), Some("UTC"));
    assert!(rt_tz::names().count() > 590);
}

#[test]
fn rules_after_the_last_transition_follow_the_posix_footer() {
    assert_eq!(offset("Europe/Madrid", at(2050, 7, 1, 12)), 2 * 3600);
    assert_eq!(offset("Europe/Madrid", at(2050, 1, 1, 12)), 3600);
    assert_eq!(offset("America/Santiago", at(2100, 1, 1, 12)), -3 * 3600);
    assert_eq!(offset("America/Santiago", at(2100, 7, 1, 12)), -4 * 3600);
    // 2026b and later: British Columbia stays at −07 from March 2026 and Morocco at +00 from September.
    assert_eq!(offset("America/Vancouver", at(2026, 12, 1, 12)), -7 * 3600);
    assert_eq!(offset("Africa/Casablanca", at(2026, 7, 1, 12)), 3600);
    assert_eq!(offset("Africa/Casablanca", at(2040, 7, 1, 12)), 0);
    let z = Zone::named("Australia/Lord_Howe").expect("a zone");
    assert_eq!(z.at(at(2060, 1, 1, 0)).offset, 11 * 3600);
    assert_eq!(z.at(at(2060, 7, 1, 0)).offset, 10 * 3600 + 1800);
}

#[test]
fn daylight_saving_changes_happen_at_their_instant() {
    let madrid = Zone::named("Europe/Madrid").expect("a zone");
    // 2026-03-29 01:00Z: 02:00 CET becomes 03:00 CEST.
    let change = at(2026, 3, 29, 1);
    assert_eq!(madrid.at(change - 1).offset, 3600);
    assert_eq!(madrid.at(change - 1).abbr, "CET");
    assert_eq!(madrid.at(change).offset, 7200);
    assert!(madrid.at(change).dst);
    assert_eq!(madrid.at(change).abbr, "CEST");
    // 2026-10-25 01:00Z: 03:00 CEST becomes 02:00 CET.
    let back = at(2026, 10, 25, 1);
    assert_eq!(madrid.at(back - 1).offset, 7200);
    assert_eq!(madrid.at(back).offset, 3600);
    // Local 02:30 that night does not exist: read with the offset before (01:30Z, 03:30 local).
    assert_eq!(madrid.utc_of(at(2026, 3, 29, 2) + 1800), at(2026, 3, 29, 1) + 1800);
    // Local 02:30 in October happens twice: the first one is 00:30Z.
    assert_eq!(madrid.utc_of(at(2026, 10, 25, 2) + 1800), at(2026, 10, 25, 0) + 1800);
    // Local 01:30 and 03:30 that night happen once.
    assert_eq!(madrid.utc_of(at(2026, 10, 25, 1) + 1800), at(2026, 10, 24, 23) + 1800);
    assert_eq!(madrid.utc_of(at(2026, 10, 25, 3) + 1800), at(2026, 10, 25, 2) + 1800);
    assert_eq!(madrid.utc_of(at(2026, 3, 29, 3) + 1800), at(2026, 3, 29, 1) + 1800);
    // An ordinary local time.
    assert_eq!(madrid.utc_of(at(2026, 7, 1, 14)), at(2026, 7, 1, 12));
}

#[test]
fn a_day_that_a_zone_skips_is_read_with_the_offset_before_it() {
    // Samoa went from 29 December 2011 at −10 to 31 December at +14.
    let apia = Zone::named("Pacific/Apia").expect("a zone");
    let change = at(2011, 12, 30, 10);
    assert_eq!((apia.at(change - 1).offset, apia.at(change).offset), (-10 * 3600, 14 * 3600));
    assert_eq!(apia.utc_of(at(2011, 12, 30, 12)), at(2011, 12, 30, 22));
    assert_eq!(apia.utc_of(at(2011, 12, 29, 23)), change - 3600);
    assert_eq!(apia.utc_of(at(2011, 12, 31, 0)), change);
}

#[test]
fn the_spans_of_every_zone_follow_each_other() {
    for name in rt_tz::names() {
        let zone = Zone::named(name).expect("a zone");
        let mut span = zone.span(i64::MIN);
        assert_eq!(span.start, None, "{name}");
        while let Some(end) = span.end.filter(|end| *end < at(2100, 1, 1, 0)) {
            assert_eq!(zone.span(end - 1).end, Some(end), "{name}");
            let next = zone.span(end);
            assert_eq!((next.start, next.local), (Some(end), zone.at(end)), "{name}");
            // The first instant that reads as a local time is never after another that does.
            for utc in [end - 7200, end - 1, end, end + 7200] {
                let local = utc + i64::from(zone.at(utc).offset);
                let back = zone.utc_of(local);
                assert!(
                    back <= utc && back + i64::from(zone.at(back).offset) == local,
                    "{name} {utc}"
                );
            }
            span = next;
        }
        for secs in [i64::MIN, i64::MAX] {
            assert_eq!(zone.span(secs).local, zone.at(secs), "{name}");
            let _ = zone.utc_of(secs);
        }
    }
}

/// What a zone gives does not depend on what the thread asked before, of this zone or of another one.
#[test]
fn an_answer_is_the_same_after_any_other() {
    let utc = Zone::named("UTC").expect("a zone");
    for name in rt_tz::names().step_by(7) {
        let zone = Zone::named(name).expect("a zone");
        for year in [1890, 1945, 1999, 2026, 2060] {
            for hour in (0..366 * 24).step_by(97) {
                let secs = at(year, 1, 1, 0) + hour * 3600;
                let _ = utc.span(0);
                let (local, span) = (zone.at(secs), zone.span(secs));
                assert_eq!((zone.at(secs), zone.span(secs)), (local, span), "{name} {secs}");
                for edge in span.start.into_iter().chain(span.end) {
                    let near = [edge - 1, edge].map(|secs| zone.at(secs));
                    let _ = utc.span(0);
                    assert_eq!([edge - 1, edge].map(|secs| zone.at(secs)), near, "{name} {edge}");
                    let _ = zone.span(secs);
                }
            }
        }
    }
}

#[test]
fn a_name_in_any_case_is_one_zone() {
    let lower: std::collections::BTreeSet<String> =
        rt_tz::names().map(str::to_ascii_lowercase).collect();
    assert_eq!(lower.len(), rt_tz::names().count());
    for name in rt_tz::names() {
        for written in [name.to_owned(), name.to_ascii_lowercase(), name.to_ascii_uppercase()] {
            assert_eq!(
                Zone::in_any_case(&written).map(|zone| zone.name()),
                Some(name),
                "{written}"
            );
        }
    }
    assert!(Zone::in_any_case("europe/nowhere").is_none());
    assert!(Zone::named("europe/madrid").is_none());
}
