//! The automata of `re` (025 FR-003), compared with the engine of `RegExp`, which goes back.

use std::ops::Range;

use rt_std_lang::regexp::{Pattern, Text};
use rt_std_text::dfa::{Dfa, Place, compile};

/// The tables of a pattern that has an automaton.
fn tables(source: &str, flags: &str) -> Vec<u8> {
    compile(source.as_bytes(), flags.as_bytes())
        .unwrap()
        .unwrap_or_else(|| panic!("/{source}/{flags} has no automaton"))
}

/// The place in units of the first match from a unit.
fn found(tables: &[u8], text: &[u8], from: usize) -> Option<Range<usize>> {
    let dfa = Dfa::new(tables).unwrap();
    let from = dfa.place(text, from)?;
    let found = dfa.find(text, from);
    assert_eq!(dfa.test(text, from), found.is_some());
    found.map(|found| found.start.unit()..found.end.unit())
}

/// Compares the first match from each unit of a text with that of the engine.
fn compare(source: &str, flags: &str, text: &[u8]) {
    let tables = tables(source, flags);
    let pattern = Pattern::new(source.as_bytes(), flags.as_bytes()).unwrap();
    let read = Text::new(text);
    for from in 0..=read.len() {
        let Ok(expected) = pattern.exec(&read, from) else { continue };
        let expected = expected.map(|found| found.range);
        let text_shown = String::from_utf8_lossy(text);
        assert_eq!(found(&tables, text, from), expected, "/{source}/{flags} in {text_shown:?} from {from}");
    }
}

/// A sequence of numbers, the same for each seed.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((mixed ^ mixed >> 31) % limit as u64).unwrap()
    }

    fn one_of<'t>(&mut self, all: &[&'t str]) -> &'t str {
        all[self.below(all.len())]
    }

    /// A pattern with parts inside it to a depth.
    fn pattern(&mut self, depth: usize) -> String {
        const ATOMS: [&str; 17] =
            ["a", "b", "c", "é", "K", ".", "[ab]", "[^a]", r"\w", r"\W", r"\d", "", "^", "$", r"\b", r"\B", r"\s"];
        const TIMES: [&str; 14] =
            ["*", "+", "?", "*?", "+?", "??", "{2}", "{0,2}", "{1,3}?", "{2,}", "{0}", "{2,}?", "{0,1}?", "{3}"];
        if depth == 0 {
            return self.one_of(&ATOMS).to_owned();
        }
        match self.below(6) {
            0 => self.one_of(&ATOMS).to_owned(),
            1 | 2 => format!("{}{}", self.pattern(depth - 1), self.pattern(depth - 1)),
            3 => format!("(?:{}|{})", self.pattern(depth - 1), self.pattern(depth - 1)),
            4 => format!("({})", self.pattern(depth - 1)),
            _ => format!("(?:{}){}", self.pattern(depth - 1), self.one_of(&TIMES)),
        }
    }

    fn text(&mut self) -> String {
        const PIECES: [&str; 14] =
            ["a", "a", "b", "b", "c", "A", "K", "1", " ", "\n", "é", "\u{212A}", "\u{2028}", "😀"];
        // The first pieces are of ASCII, which the search reads by chunks of eight.
        let (length, pieces) =
            if self.below(3) == 0 { (12 + self.below(20), 10) } else { (self.below(9), PIECES.len()) };
        (0..length).map(|_| self.one_of(&PIECES[..pieces])).collect()
    }
}

#[test]
fn a_pattern_gives_the_first_match_and_its_first_alternative() {
    let cases: [(&str, &str, &str, Option<Range<usize>>); 14] = [
        (r"\d{4}-\d{2}", "", "from 2026-12 on", Some(5..12)),
        ("a|ab", "", "ab", Some(0..1)),
        ("(?:a|ab)(?:c|bcd)", "", "abcd", Some(0..4)),
        ("a+?", "", "caaa", Some(1..2)),
        ("a*", "", "baa", Some(0..0)),
        ("^b", "", "a\nb", None),
        ("^b$", "m", "a\nb\nc", Some(2..3)),
        (r"\bto\b", "", "stop to", Some(5..7)),
        ("É", "i", "café", Some(3..4)),
        (r"\bk\b", "iu", "\u{212A}", Some(0..1)),
        (".", "", "😀", Some(0..1)),
        (".", "u", "😀", Some(0..2)),
        ("b", "y", "ab", None),
        ("[]", "", "a", None),
    ];
    for (source, flags, text, expected) in cases {
        assert_eq!(found(&tables(source, flags), text.as_bytes(), 0), expected, "/{source}/{flags}");
        compare(source, flags, text.as_bytes());
    }
}

/// A turn that reads nothing is refused, and then the engine tries what is left of the turn.
#[test]
fn a_loop_refuses_the_turns_that_read_nothing() {
    let sources = [
        "(?:a?(?:|c))*",
        "(?:|a)*",
        "(?:|a)+",
        "(?:a?b??)*",
        "(?:(?:a|)*?c?)*",
        "(?:a*?){2,}?b",
        r"(?:\b|a)*",
        "(?:a??){3}",
    ];
    for source in sources {
        for text in ["", "a", "ac", "aca", "aaa", "abab", "cab", "bacb"] {
            compare(source, "", text.as_bytes());
        }
    }
}

#[test]
fn lone_surrogates_and_halves_are_units() {
    let texts: [&[u8]; 4] = [b"\xED\xA0\xBD", b"a\xED\xB8\x80b", "x😀y".as_bytes(), "😀😀".as_bytes()];
    for (source, flags) in
        [("[\\uD83D]", ""), ("[^x]", ""), ("[^x]", "u"), ("\\uDE00", ""), ("\\uD83D", "u"), ("😀", ""), ("😀+", "u")]
    {
        for text in texts {
            compare(source, flags, text);
        }
    }
}

#[test]
fn the_sets_of_the_flag_v_are_read() {
    for text in ["1\u{FE0F}\u{20E3}", "1", "xKk", "ab"] {
        compare(r"\p{Emoji_Keycap_Sequence}", "v", text.as_bytes());
        compare(r"[\q{ab|a|K}]", "vi", text.as_bytes());
        compare(r"\p{L}+", "u", text.as_bytes());
    }
}

/// Runs of one character longer than what the search reads at once.
#[test]
fn long_runs_end_where_they_end() {
    for length in 0..40 {
        let text = format!("{}{}{}é{}", " ".repeat(length), "a".repeat(length), "1".repeat(3), "a".repeat(length));
        for source in ["a+", r"a+\d", r"\d+", r"a+$", r"\s+a", "é.*", "[^1]+"] {
            let tables = tables(source, "");
            let expected = Pattern::new(source.as_bytes(), b"").unwrap().exec(&Text::new(text.as_bytes()), 0).unwrap();
            assert_eq!(found(&tables, text.as_bytes(), 0), expected.map(|found| found.range), "{source} {length}");
        }
    }
}

#[test]
fn every_pattern_of_a_sample_finds_what_the_engine_finds() {
    const FLAGS: [&str; 9] = ["", "", "i", "m", "s", "u", "iu", "ims", "y"];
    let mut compared = 0;
    for seed in 0..6000 {
        let mut numbers = Numbers(seed);
        let depth = 1 + numbers.below(4);
        let (source, flags) = (numbers.pattern(depth), numbers.one_of(&FLAGS));
        if compile(source.as_bytes(), flags.as_bytes()).unwrap().is_none() {
            continue;
        }
        compared += 1;
        for _ in 0..4 {
            compare(&source, flags, numbers.text().as_bytes());
        }
    }
    assert!(compared > 5900, "{compared}");
}

#[test]
fn what_an_automaton_cannot_match_has_none() {
    for source in [r"(a)\1", "a(?=b)", "(?<!a)b", "(?:a|b)*a(?:a|b){20}", "a{100000}", "(?:(?:a{1000}){1000}){1000}"] {
        assert_eq!(compile(source.as_bytes(), b"").unwrap(), None, "{source}");
    }
    assert!(compile(b"(", b"").is_err());
    assert!(compile(b"a", b"q").is_err());
}

#[test]
fn tables_that_are_not_those_of_an_automaton_are_refused() {
    let whole = tables("a", "");
    for length in 0..whole.len() {
        assert!(Dfa::new(&whole[..length]).is_none(), "{length}");
    }
}

#[test]
fn a_place_outside_the_text_is_none() {
    let tables = tables("a", "");
    let dfa = Dfa::new(&tables).unwrap();
    assert_eq!(dfa.place("é".as_bytes(), 1).map(Place::unit), Some(1));
    assert_eq!(dfa.place("é".as_bytes(), 2), None);
}

/// The engine takes a time that is exponential in the length of this text.
#[test]
fn a_text_that_almost_matches_is_read_once() {
    let text = [b"a".repeat(1_000_000), b"!".to_vec()].concat();
    assert_eq!(found(&tables("^(a+)+$", ""), &text, 0), None);
}

#[test]
fn matches_follow_each_other() {
    let all = |source: &str, flags: &str, text: &str| -> Vec<Range<usize>> {
        let tables = tables(source, flags);
        let matches = Dfa::new(&tables).unwrap().matches(text.as_bytes(), Place::START).collect::<Vec<_>>();
        matches.iter().map(|found| found.start.unit()..found.end.unit()).collect()
    };
    for (source, flags) in [("a", ""), ("a*", ""), ("", ""), ("", "u"), (r"\b", ""), ("[^a]", ""), ("$", "")] {
        for text in ["", "aabab", "é😀a", "😀"] {
            let pattern = Pattern::new(source.as_bytes(), format!("{flags}g").as_bytes()).unwrap();
            let expected = pattern.matches(&Text::new(text.as_bytes()), 0).unwrap();
            let expected: Vec<_> = expected.into_iter().map(|found| found.range).collect();
            assert_eq!(all(source, flags, text), expected, "/{source}/{flags} in {text}");
        }
    }
}
