//! The messages of `rt:i18n` as the compiler reads them (049 FR-002, FR-003).

use rt_std_text::message::{Takes, placeholders};

fn found(text: &str) -> Vec<(String, Takes)> {
    let found = placeholders(text).expect("a message");
    found.into_iter().map(|one| (one.name, one.takes)).collect()
}

fn refused(text: &str) -> String {
    placeholders(text).expect_err("no message").0
}

#[test]
fn a_message_says_its_placeholders_once_and_in_order() {
    assert_eq!(found("no placeholder"), []);
    assert_eq!(found("{b} { a } {b}"), [("a".to_owned(), Takes::Any), ("b".to_owned(), Takes::Any)]);
    let all = "{n, number} {p, number, percent} {c, number, ::currency/EUR} {d, date} {t, time, short} {g, select, x {{w}} other {}}";
    let takes = [
        ("c", Takes::Number),
        ("d", Takes::Date),
        ("g", Takes::Text),
        ("n", Takes::Number),
        ("p", Takes::Number),
        ("t", Takes::Date),
        ("w", Takes::Any),
    ];
    assert_eq!(found(all), takes.map(|(name, takes)| (name.to_owned(), takes)));
    let nested = "{n, plural, offset:1 =0 {none} one {{host} and #} other {{m, selectordinal, few {#rd} other {#th}}}}";
    assert_eq!(found(nested).iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["host", "m", "n"]);
    assert_eq!(found("{n, plural, offset: 2 other {#}}"), [("n".to_owned(), Takes::Number)]);
}

#[test]
fn an_apostrophe_quotes_the_characters_of_the_syntax() {
    assert_eq!(found("it's ''{a}'' '{b}' 'c' '{it''s}' {d}").len(), 2);
    assert_eq!(found("{n, plural, other {'#' '}' #}}").len(), 1);
    assert_eq!(found("'{never closed"), []);
}

#[test]
fn what_is_no_message_says_why() {
    let cases = [
        ("{", "the brace at 0 has no name after it"),
        ("é😀 } b", "the brace at 4 closes nothing"),
        ("{a", "the brace at 0 is not closed"),
        ("{a b}", "the placeholder at 0 has no `,` at 3"),
        ("{n, colour}", "`colour` is not a type of a placeholder"),
        ("{n, number, loud}", "`loud` is not a style of `number`"),
        ("{n, number, ::currency/eur}", "`::currency/eur` is not a style of `number`"),
        ("{n, date, percent}", "`percent` is not a style of `date`"),
        ("{n, plural, one {x}}", "the placeholder at 0 has no case `other`"),
        ("{n, plural, lots {x} other {y}}", "`lots` is not a case of the placeholder at 0"),
        ("{n, plural, =x {x} other {y}}", "`=x` is not a case of the placeholder at 0"),
        ("{n, plural, one {x} one {z} other {y}}", "the case `one` is there twice"),
        ("{n, plural, offset:x other {y}}", "`x` is not the offset of a plural"),
        ("{n, select, a {x} other {y}", "the brace at 0 is not closed"),
        ("{n, select, a x}", "the placeholder at 0 has no `{` at 14"),
        ("{n, number, percent", "the brace at 0 is not closed"),
    ];
    for (text, why) in cases {
        assert_eq!(refused(text), why, "{text}");
    }
}
