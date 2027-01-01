//! The dates of HTTP, and what a client gets of a stored body by its conditions and its range.

use rt_std_http::date;
use rt_std_http::stored::{Selection, Stored, selection};

const TIME: i64 = 784_111_777;
const DATE: &str = "Sun, 06 Nov 1994 08:49:37 GMT";
/// One second after [`TIME`].
const LATER: &str = "Sun, 06 Nov 1994 08:49:38 GMT";
const EARLIER: &str = "Sun, 06 Nov 1994 08:49:36 GMT";
const NOW: i64 = TIME + 1000;

#[test]
fn a_date_is_written_and_read() {
    assert_eq!(date::written(TIME), DATE);
    assert_eq!(date::written(0), "Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(date::written(-1), "Wed, 31 Dec 1969 23:59:59 GMT");
    for text in [DATE, "Sunday, 06-Nov-94 08:49:37 GMT", "Sun Nov  6 08:49:37 1994"] {
        assert_eq!(date::read(text, NOW), Some(TIME), "{text}");
    }
    assert_eq!(date::read("Sat, 29 Feb 2020 23:59:60 GMT", NOW), Some(1_583_020_800));
}

#[test]
fn a_year_of_two_digits_is_at_most_fifty_years_ahead() {
    let year = |short: &str| {
        let time = date::read(&format!("Sunday, 01-Jan-{short} 00:00:00 GMT"), NOW).expect("a date");
        date::written(time)[12..16].to_owned()
    };
    assert_eq!([year("44"), year("45"), year("00"), year("94")], ["2044", "1945", "2000", "1994"]);
}

#[test]
fn what_is_not_a_date_has_no_time() {
    for text in [
        "",
        "yesterday",
        "Sun, 06 Nov 1994 08:49:37",
        "Sun, 06 Nov 1994 08:49:37 CET",
        "Sun, 06 Nov 1994 24:49:37 GMT",
        "Sun, 06 Nov 1994 08:60:37 GMT",
        "Sun, 06 Nov 1994 08:49 GMT",
        "Sun, 06 Nov 1994 08:49:37:1 GMT",
        "Sun, 31 Feb 1994 08:49:37 GMT",
        "Sun, 00 Nov 1994 08:49:37 GMT",
        "Sun, 06 nov 1994 08:49:37 GMT",
        "Sun, +6 Nov 1994 08:49:37 GMT",
    ] {
        assert_eq!(date::read(text, NOW), None, "{text}");
    }
}

fn asked(method: &str, headers: &[(&str, &str)]) -> Selection {
    let headers: Vec<_> = headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    selection(method, &headers, Stored { length: 100, tag: "\"a,b\"", modified: Some(TIME) }, NOW)
}

#[test]
fn a_range_gives_a_part() {
    for (range, expected) in [
        ("bytes=0-9", Selection::Part(0, 10)),
        ("bytes=90-", Selection::Part(90, 10)),
        ("bytes=90-200", Selection::Part(90, 10)),
        ("Bytes = 99-99", Selection::Part(99, 1)),
        ("bytes=-10", Selection::Part(90, 10)),
        ("bytes=-1000", Selection::Part(0, 100)),
        ("bytes=0-99999999999999999999999", Selection::Part(0, 100)),
        ("bytes=100-", Selection::Outside),
        ("bytes=99999999999999999999999-", Selection::Outside),
        ("bytes=-0", Selection::Outside),
        // What is not one range is as if it did not come.
        ("bytes=0-1,5-6", Selection::Whole),
        ("bytes=9-1", Selection::Whole),
        ("bytes=-", Selection::Whole),
        ("bytes=a-9", Selection::Whole),
        ("bytes=1-b", Selection::Whole),
        ("bytes=+1-2", Selection::Whole),
        ("lines=0-9", Selection::Whole),
        ("bytes", Selection::Whole),
    ] {
        assert_eq!(asked("GET", &[("Range", range)]), expected, "{range}");
        assert_eq!(asked("HEAD", &[("Range", range)]), Selection::Whole, "{range}");
    }
    assert_eq!(asked("GET", &[("range", "bytes=0-1"), ("range", "bytes=2-3")]), Selection::Whole);
}

#[test]
fn an_empty_body_has_no_parts() {
    let of_empty = |range: &str| {
        let headers = [("range".to_owned(), range.to_owned())];
        selection("GET", &headers, Stored { length: 0, tag: "\"a\"", modified: None }, NOW)
    };
    assert_eq!([of_empty("bytes=0-"), of_empty("bytes=-5")], [Selection::Outside, Selection::Whole]);
}

#[test]
fn a_client_that_has_the_body_gets_nothing() {
    for (name, value, expected) in [
        ("if-none-match", "\"a,b\"", Selection::Same),
        ("if-none-match", "\"x\", W/\"a,b\"", Selection::Same),
        ("if-none-match", "*", Selection::Same),
        ("if-none-match", "\"a\"", Selection::Whole),
        ("if-modified-since", DATE, Selection::Same),
        ("if-modified-since", LATER, Selection::Same),
        ("if-modified-since", EARLIER, Selection::Whole),
        ("if-modified-since", "never", Selection::Whole),
    ] {
        assert_eq!(asked("GET", &[(name, value)]), expected, "{name}: {value}");
        assert_eq!(asked("HEAD", &[(name, value)]), expected, "{name}: {value}");
    }
    // The tag says more than the date.
    assert_eq!(asked("GET", &[("if-none-match", "\"x\""), ("if-modified-since", DATE)]), Selection::Whole);
    assert_eq!(asked("PUT", &[("if-none-match", "*")]), Selection::Changed);
    assert_eq!(asked("PUT", &[("if-modified-since", DATE)]), Selection::Whole);
}

#[test]
fn an_empty_tag_is_none() {
    for (name, value) in [("if-none-match", ""), ("if-none-match", "\"x\","), ("if-none-match", "W/")] {
        let headers = [(name.to_owned(), value.to_owned())];
        let stored = Stored { length: 100, tag: "", modified: None };
        assert_eq!(selection("GET", &headers, stored, NOW), Selection::Whole, "{name}: {value}");
    }
}

#[test]
fn a_client_that_wants_another_body_gets_an_error() {
    for (name, value, expected) in [
        ("if-match", "\"a,b\"", Selection::Whole),
        ("if-match", "*", Selection::Whole),
        ("if-match", "W/\"a,b\"", Selection::Changed),
        ("if-match", "\"x\"", Selection::Changed),
        ("if-unmodified-since", DATE, Selection::Whole),
        ("if-unmodified-since", EARLIER, Selection::Changed),
    ] {
        assert_eq!(asked("GET", &[(name, value)]), expected, "{name}: {value}");
    }
    assert_eq!(asked("GET", &[("if-match", "\"a,b\""), ("if-unmodified-since", EARLIER)]), Selection::Whole);
}

#[test]
fn a_part_goes_only_with_the_same_body() {
    let range = |known| asked("GET", &[("range", "bytes=0-9"), ("if-range", known)]);
    assert_eq!([range("\"a,b\""), range(DATE)], [Selection::Part(0, 10); 2]);
    assert_eq!([range("\"x\""), range(EARLIER), range(LATER), range("W/\"a,b\"")], [Selection::Whole; 4]);
    // A date of this same second may be of another body, and a weak tag too.
    let headers = [("range", "bytes=0-9"), ("if-range", DATE)].map(|(name, value)| (name.to_owned(), value.to_owned()));
    let stored = Stored { length: 100, tag: "W/\"a\"", modified: Some(TIME) };
    assert_eq!(selection("GET", &headers, stored, TIME), Selection::Whole);
}

#[test]
fn each_selection_has_its_status_and_its_range() {
    for (selection, status, range) in [
        (Selection::Whole, 200, None),
        (Selection::Part(90, 10), 206, Some("bytes 90-99/100")),
        (Selection::Same, 304, None),
        (Selection::Changed, 412, None),
        (Selection::Outside, 416, Some("bytes */100")),
    ] {
        assert_eq!((selection.status(), selection.content_range(100).as_deref()), (status, range));
    }
}
