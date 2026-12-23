//! The regular expressions of `rt:text` (025 FR-003): with an automaton and without one, they give what `RegExp` gives.

use std::ops::Range;

use rt_std_lang::regexp::{Pattern, Text};
use rt_std_text::dfa;
use rt_std_text::regex::{Failure, Found, Regex, split_template};

/// Patterns with an automaton, and after them others with a reference or a lookaround.
const PATTERNS: [&str; 16] = [
    "",
    "a",
    "a*",
    "(a)(b)?",
    r"(\d+)-(?<month>\d\d)",
    "(?:(a)|b)*",
    "(?<x>a)|(?<x>b)",
    "a|(b)|",
    r"\b",
    "$",
    ".",
    r"(a)\1",
    "(?=(a))",
    "(?<=(a))b",
    "(?!a)(.)",
    r"(?<q>['é]).*?\k<q>",
];
const TEXTS: [&str; 9] =
    ["", "a", "aab", "ba ab", "2026-12 and 2025-01", "é'aé' 'é", "\u{1F600}a\u{1F600}", "abab\nb", "xyz"];

fn regex(source: &str, flags: &str) -> Regex {
    Regex::new(source.as_bytes(), flags.as_bytes()).expect(source)
}

/// What the engine of `RegExp` gives for each match.
fn expected(source: &str, flags: &str, text: &str, from: usize) -> Vec<Found> {
    let pattern = Pattern::new(source.as_bytes(), format!("{flags}g").as_bytes()).expect(source);
    let matches = pattern.matches(&Text::new(text.as_bytes()), from).expect("few steps");
    matches.into_iter().map(|found| [vec![Some(found.range)], found.captures].concat()).collect()
}

/// These units of `text`.
fn cut(text: &str, at: Range<usize>) -> String {
    let units: Vec<u16> = text.encode_utf16().skip(at.start).take(at.len()).collect();
    String::from_utf16_lossy(&units)
}

/// Compares every search in `text` with those of `RegExp`.
fn compare(source: &str, flags: &str, text: &str) {
    let (regex, bytes) = (regex(source, flags), text.as_bytes());
    let length = text.encode_utf16().count();
    for from in 0..=length {
        let shown = format!("/{source}/{flags} in {text:?} from {from}");
        let all = expected(source, flags, text, from);
        let first: Vec<Found> = all.first().cloned().into_iter().collect();
        let whole: Vec<Found> = all.iter().map(|found| found[..1].to_vec()).collect();
        assert_eq!(regex.matches(bytes, from, usize::MAX, true).unwrap(), all, "{shown}");
        assert_eq!(regex.matches(bytes, from, 1, true).unwrap(), first, "{shown}");
        assert_eq!(regex.matches(bytes, from, usize::MAX, false).unwrap(), whole, "{shown}");
    }
    let is_found = !expected(source, flags, text, 0).is_empty();
    assert_eq!(regex.test(bytes).unwrap(), is_found, "/{source}/{flags} in {text:?}");
    assert!(regex.matches(bytes, length + 1, 1, true).unwrap().is_empty());
}

#[test]
fn the_matches_are_those_of_regexp() {
    for source in PATTERNS {
        for flags in ["", "u", "y", "i"] {
            for text in TEXTS {
                compare(source, flags, text);
            }
        }
    }
}

#[test]
fn the_pieces_are_those_of_regexp() {
    for source in PATTERNS {
        let (regex, pattern) = (regex(source, ""), Pattern::new(source.as_bytes(), b"g").expect(source));
        for text in TEXTS {
            for limit in [0, 1, 3, usize::MAX] {
                let expected = pattern.split(&Text::new(text.as_bytes()), limit).unwrap();
                assert_eq!(regex.split(text.as_bytes(), limit).unwrap(), expected, "/{source}/ {text:?} {limit}");
            }
        }
    }
}

#[test]
fn the_replacements_are_those_of_regexp() {
    for source in PATTERNS {
        let (regex, pattern) = (regex(source, ""), Pattern::new(source.as_bytes(), b"g").expect(source));
        for text in TEXTS {
            let read = Text::new(text.as_bytes());
            let all = pattern.matches(&read, 0).unwrap();
            for by in ["", "-", "<$&$1$<x>$$>", "$`|$'"] {
                for most in [1, usize::MAX] {
                    let expected = pattern.replace(&read, &all[..all.len().min(most)], by.as_bytes()).unwrap();
                    let replaced = regex.replace(text.as_bytes(), by.as_bytes(), 0, most).unwrap();
                    assert_eq!(replaced, expected, "/{source}/ {text:?} {by} {most}");
                }
            }
        }
    }
}

#[test]
fn each_group_has_its_name() {
    assert_eq!(regex("(a)(?<b>c)(?:d)", "").names(), ["", "b"]);
    assert_eq!(regex("(?<x>a)|(?<x>b)", "").names(), ["x", "x"]);
    assert!(regex("a", "").names().is_empty());
}

#[test]
fn a_wrong_pattern_has_the_message_of_its_error() {
    let message = |source: &[u8], flags: &[u8]| Regex::new(source, flags).unwrap_err().to_string();
    assert!(message(b"(a", b"").starts_with("Invalid regular expression: /(a/: "));
    assert!(message(b"a", b"z").contains("'z'"));
}

#[test]
fn a_pattern_without_an_automaton_has_a_limit_of_steps() {
    let text = "a".repeat(64);
    let slow = regex(r"^(?:(a+)+\1)+$b", "");
    assert_eq!(slow.test(text.as_bytes()), Err(Failure::Steps));
    assert_eq!(slow.matches(text.as_bytes(), 0, 1, true), Err(Failure::Steps));
    // The same shape with an automaton takes one step for each character.
    assert_eq!(regex("^(?:(a+)+)+$b", "").test(text.as_bytes()), Ok(false));
}

#[test]
fn the_places_count_utf16_units() {
    let text = "\u{1F600} 2026-12";
    let found = regex(r"(?<year>\d+)-(\d+)", "").matches(text.as_bytes(), 0, 1, true).unwrap();
    let parts: Vec<String> = found[0].iter().flatten().map(|at| cut(text, at.clone())).collect();
    assert_eq!(parts, ["2026-12", "2026", "12"]);
}

#[test]
fn the_flags_of_a_template_follow_its_last_slash() {
    let templates = ["a", "a/", "a/gi", "a/b", "a/b/i", "/i", "a/ib"].map(split_template);
    assert_eq!(templates, [("a", ""), ("a", ""), ("a", "gi"), ("a/b", ""), ("a/b", "i"), ("", "i"), ("a/ib", "")]);
}

#[test]
fn a_pattern_takes_the_tables_that_were_made_before() {
    let source = br"(\d+)-(\d+)";
    let tables = dfa::compile(source, b"").unwrap().unwrap().leak();
    let regex = Regex::with_tables(source, b"", tables).unwrap();
    assert_eq!(regex.matches(b"1-22", 0, 1, true).unwrap(), [vec![Some(0..4), Some(0..1), Some(2..4)]]);
    assert!(Regex::with_tables(source, b"", &tables[1..]).is_none());
}
