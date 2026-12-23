//! The questions of `std/lang/intl.ts`, with the answers of Node 24.

use std::cmp::Ordering;

use rt_cldr::{BUNDLES, COLLATION_LOCALES, COLLATION_ROOT};
use rt_std_lang::intl::resolve::{InvalidOptions, Options};
use rt_std_lang::intl::service::{Data, Kind, Service};

const DATA: Data<'static> =
    Data { bundles: BUNDLES, collation_root: COLLATION_ROOT, collation_locales: COLLATION_LOCALES, usual: "en-US" };
/// 2026-12-23T10:05:00Z and two hours later.
const NOON: &str = "1798020300000";
const LATER: &str = "1798027500000";

fn service() -> Service<'static> {
    Service::new(DATA, "UTC").expect("the data of rt-cldr")
}

/// An answer as it is read best: `·` between the fields and `|` at the end of each part.
fn read(answer: &str) -> String {
    answer.replace('\u{1f}', "·").replace('\u{1e}', "|")
}

/// The options that a formatter resolves for `locales`.
fn resolved(service: &Service<'_>, kind: Kind, locales: &str, asked: &[(&str, &str)]) -> String {
    let mut options = Options::default();
    for (name, value) in asked {
        options.put(name, value);
    }
    service.resolve(kind, locales, &options.to_string()).expect("options that are right")
}

#[test]
fn numbers_and_their_ranges() {
    let service = service();
    let euros = resolved(&service, Kind::Number, "es ", &[("style", "currency"), ("currency", "EUR")]);
    let ask = |question: &str| read(&service.ask(Kind::Number, &euros, question).unwrap());
    assert_eq!(service.number(&euros, 12_345.5).unwrap(), "12.345,50\u{a0}€");
    assert_eq!(ask("f12345678901234567890"), "12.345.678.901.234.567.890,00\u{a0}€");
    assert_eq!(ask("f-Infinity"), "-∞\u{a0}€");
    assert_eq!(ask("fseven"), "NaN\u{a0}€");
    assert_eq!(ask("p1.5"), "integer·1|decimal·,|fraction·50|literal·\u{a0}|currency·€|");
    assert_eq!(ask("r3\u{1f}5"), "3,00-5,00\u{a0}€");
    assert_eq!(
        ask("s3\u{1f}5"),
        "integer·3·startRange|decimal·,·startRange|fraction·00·startRange|literal·-·shared|integer·5·endRange|\
         decimal·,·endRange|fraction·00·endRange|literal·\u{a0}·shared|currency·€·shared|"
    );
    assert!(service.ask(Kind::Number, &euros, "x1").is_err());
    assert!(service.ask(Kind::Number, &euros, "").is_err());
}

#[test]
fn instants_and_their_ranges() {
    let service = service();
    let day = resolved(&service, Kind::Date, "es ", &[]);
    let hour = resolved(&service, Kind::Time, "es ", &[]);
    let both = resolved(&service, Kind::DateAndTime, "es ", &[]);
    let moment = resolved(&service, Kind::Moment, "es ", &[("timeStyle", "short")]);
    let noon = NOON.parse().unwrap();
    assert_eq!(service.date(Kind::Date, &day, noon).unwrap(), "23/12/2026");
    assert_eq!(service.date(Kind::Time, &hour, noon).unwrap(), "10:05:00");
    assert_eq!(service.date(Kind::DateAndTime, &both, noon).unwrap(), "23/12/2026, 10:05:00");
    let ask = |question: String| read(&service.ask(Kind::Moment, &moment, &question).unwrap());
    assert_eq!(ask(format!("p{NOON}")), "hour·10|literal·:|minute·05|");
    assert_eq!(ask(format!("r{NOON}\u{1f}{LATER}")), "10:05\u{2013}12:05");
    let parts = ask(format!("s{NOON}\u{1f}{LATER}"));
    assert!(parts.starts_with("hour·10·startRange|literal·:·startRange|"), "{parts}");
    let shown = ask("o".to_owned());
    assert!(shown.contains("timeZone·UTC|") && shown.contains("timeStyle·short|"), "{shown}");
    assert!(service.ask(Kind::Moment, &moment, "x1").is_err());
}

#[test]
fn words() {
    let service = service();
    let ask = |kind, options: &str, question: &str| read(&service.ask(kind, options, question).unwrap());
    let plural = resolved(&service, Kind::Plural, "en ", &[("type", "ordinal")]);
    assert_eq!(ask(Kind::Plural, &plural, "c22"), "two");
    assert_eq!(ask(Kind::Plural, &plural, "d1\u{1f}3"), "other");
    let relative = resolved(&service, Kind::Relative, "es ", &[]);
    assert_eq!(ask(Kind::Relative, &relative, "f-3\u{1f}days"), "hace 3 días");
    assert_eq!(ask(Kind::Relative, &relative, "p-3\u{1f}day"), "literal·hace |integer·3·day|literal· días|");
    assert!(service.ask(Kind::Relative, &relative, "f1\u{1f}moon").is_err());
    let list = resolved(&service, Kind::List, "es ", &[]);
    assert_eq!(ask(Kind::List, &list, "lpan\u{1e}agua\u{1e}higos\u{1e}"), "|, | e ||", "`e` before the sound of i");
    assert_eq!(ask(Kind::List, &list, "l"), "|");
    let names = resolved(&service, Kind::Names, "es ", &[("type", "region"), ("fallback", "none")]);
    assert_eq!(ask(Kind::Names, &names, "cDE"), "Alemania|");
    assert_eq!(ask(Kind::Names, &names, "cXQ"), "");
    assert!(service.ask(Kind::Names, &names, "cGermany").is_err());
    let segmenter = resolved(&service, Kind::Segmenter, "es ", &[]);
    assert!(service.ask(Kind::Segmenter, &segmenter, "f1").is_err());
}

#[test]
fn comparisons() {
    let service = service();
    let swedish = resolved(&service, Kind::Collator, "sv ", &[]);
    let german = resolved(&service, Kind::Collator, "de ", &[]);
    let base = resolved(&service, Kind::Collator, "de ", &[("sensitivity", "base")]);
    assert_eq!(service.compare(&swedish, "z", "ö").unwrap(), Ordering::Less);
    assert_eq!(service.compare(&german, "z", "ö").unwrap(), Ordering::Greater);
    assert_eq!(service.compare(&base, "a", "Ä").unwrap(), Ordering::Equal);
    assert!(service.ask(Kind::Collator, &german, "f1").is_err());
}

#[test]
fn locales_and_values() {
    let service = service();
    assert_eq!(service.canonical("en-us ES es iw ").unwrap(), "en-US es he ");
    assert_eq!(service.canonical("").unwrap(), "");
    assert_eq!(service.supported("en-us qq es-u-co-trad ", "").unwrap(), "en-US es-u-co-trad ");
    let wrong = service.canonical("en es_MX ").unwrap_err();
    assert_eq!(wrong, InvalidOptions::Range("Incorrect locale information provided: es_MX".to_owned()));
    assert!(service.canonical(" ").is_err(), "an empty tag");
    for (key, some) in [
        ("calendar", "gregory"),
        ("collation", "phonebk"),
        ("currency", "EUR"),
        ("numberingSystem", "latn"),
        ("timeZone", "Europe/Madrid"),
        ("unit", "kilometer"),
    ] {
        let values = service.values(key).unwrap();
        let values: Vec<&str> = values.split_terminator(' ').collect();
        assert!(values.contains(&some), "{key}: {values:?}");
        assert!(values.is_sorted() && values.len() > 10, "{key}: {values:?}");
    }
    assert!(service.values("colour").is_err());
}

#[test]
fn the_formatters_that_are_kept_are_the_last_used() {
    let service = service();
    let digits: Vec<String> = (1..=21).flat_map(|digits| vec![digits.to_string(); 2]).collect();
    let formats: Vec<String> = digits
        .iter()
        .enumerate()
        .map(|(at, digits)| {
            let locale = if at % 2 == 0 { "en " } else { "es " };
            resolved(&service, Kind::Number, locale, &[("minimumIntegerDigits", digits), ("useGrouping", "!false")])
        })
        .collect();
    for _ in 0..2 {
        for (format, digits) in formats.iter().zip(&digits) {
            assert_eq!(service.number(format, 1.0).unwrap().len(), digits.parse::<usize>().unwrap());
        }
    }
}

#[test]
fn the_kinds_have_their_numbers() {
    assert_eq!(Kind::numbered(Kind::Number as u8), Some(Kind::Number));
    assert_eq!(Kind::numbered(Kind::Segmenter as u8), Some(Kind::Segmenter));
    assert_eq!(Kind::numbered(Kind::Segmenter as u8 + 1), None);
}

#[test]
fn other_data_is_an_error() {
    assert!(Service::new(Data { bundles: b"", ..DATA }, "UTC").is_err());
}

#[test]
fn the_section_of_an_executable_has_the_data() {
    let data = Data { bundles: b"bundles", collation_root: b"root", collation_locales: b"", usual: "es-MX" };
    let section = data.to_section();
    let read = Data::from_section(&section).expect("the data");
    assert_eq!((read.bundles, read.collation_root, read.collation_locales), (&b"bundles"[..], &b"root"[..], &b""[..]));
    assert_eq!(read.usual, "es-MX");
    for wrong in [&section[..section.len() - 1], &section[1..], b"", b"RTLC"] {
        assert!(Data::from_section(wrong).is_none(), "{wrong:?}");
    }
    let mut newer = section;
    newer[4] = 2;
    assert!(Data::from_section(&newer).is_none());
}
