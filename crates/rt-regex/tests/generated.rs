//! Patterns made at random: none makes the engine fail, and the encodings of a text find the same.

use rt_regex::{BudgetedMatch, Regex, escape};

/// The numbers of `xorshift64`.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

const ATOMS: &[&str] = &[
    "a", "b", "c", ".", r"\w", r"\D", r"\s", "[ab]", "[^a]", "[a-c1]", r"[\d_]", r"\b", r"\B", "^",
    "$", r"\1", r"\2", " ",
];
const QUANTIFIERS: &[&str] = &[
    "*", "+", "?", "*?", "+?", "??", "{2}", "{1,3}", "{0,2}?", "{2,}",
];
const GROUPS: &[&str] = &["(", "(?:", "(?=", "(?!", "(?<=", "(?<!", "(?i:"];

fn pattern(random: &mut Random, depth: usize) -> String {
    let mut out = String::new();
    for _ in 0..=random.below(4) {
        if depth > 0 && random.below(3) == 0 {
            out += random.one(GROUPS);
            out += &pattern(random, depth - 1);
            out.push(')');
        } else {
            out += random.one(ATOMS);
        }
        if random.below(3) == 0 {
            out += random.one(QUANTIFIERS);
        }
        if random.below(8) == 0 {
            out.push('|');
        }
    }
    out
}

fn text(random: &mut Random) -> String {
    (0..random.below(24))
        .map(|_| random.one(&["a", "b", "c", "A", "B", "1", "_", " ", "\n"]))
        .collect()
}

#[test]
fn the_encodings_of_a_text_find_the_same() {
    let mut random = Random(0x5EED);
    let mut matched = 0;
    for _ in 0..30_000 {
        let pattern = pattern(&mut random, 3);
        let flags = random.one(&["", "i", "m", "s", "u", "im", "v", "iu"]);
        let Ok(re) = Regex::with_flags(&pattern, flags) else {
            continue;
        };
        let text = text(&mut random);
        let units: Vec<u16> = text.encode_utf16().collect();
        let shown = |found: BudgetedMatch| match found {
            BudgetedMatch::Match(found) => {
                Some(Some((found.range.clone(), found.captures.clone())))
            }
            BudgetedMatch::NoMatch => Some(None),
            BudgetedMatch::BudgetExhausted => None,
        };
        let found = shown(re.find_from_budgeted(&text, 0, 50_000));
        assert_eq!(
            found,
            shown(re.find_from_utf16_budgeted(&units, 0, 50_000)),
            "/{pattern}/{flags} {text:?}"
        );
        assert_eq!(
            found,
            shown(re.find_from_ucs2_budgeted(&units, 0, 50_000)),
            "/{pattern}/{flags} {text:?}"
        );
        let Some(found) = found else { continue };
        let ascii = re
            .find_ascii(&text)
            .map(|found| (found.range.clone(), found.captures.clone()));
        assert_eq!(found, ascii, "/{pattern}/{flags} {text:?}");
        matched += usize::from(found.is_some());
    }
    assert!(matched > 5_000, "{matched}");
}

#[test]
fn no_pattern_makes_the_engine_fail() {
    const PIECES: &[&str] = &[
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        "?",
        "*",
        "+",
        "|",
        r"\\",
        r"\u",
        r"\u{",
        r"\k<",
        "<",
        ">",
        "=",
        "!",
        ":",
        "-",
        "^",
        "$",
        "&&",
        "--",
        "0",
        "9",
        "99999999999",
        ",",
        "a",
        "é",
        "😀",
        r"\p{L}",
        r"\p{",
        r"\q{ab|c}",
        "i",
        r"\x4",
        r"\c",
        "\0",
    ];
    let mut random = Random(0xBAD);
    let units: Vec<u16> = "a99😀é-<=&".encode_utf16().collect();
    for _ in 0..60_000 {
        let pattern: String = (0..random.below(12)).map(|_| random.one(PIECES)).collect();
        for flags in ["", "u", "vi"] {
            if let Ok(re) = Regex::with_flags(&pattern, flags) {
                re.find_from_utf16_budgeted(&units, 0, 10_000);
                re.find_from_ucs2_budgeted(&units, 0, 10_000);
            }
        }
        let escaped = Regex::new(&escape(&pattern)).expect("an escaped text is a pattern");
        assert_eq!(
            escaped.find(&pattern).map(|found| found.range()),
            Some(0..pattern.len()),
            "{pattern:?}"
        );
    }
}

#[test]
fn a_pattern_that_nests_too_much_is_an_error() {
    for open in ["(", "(?:", "(?=", "[^", "(?<!"] {
        let close = if open.starts_with('[') { "]" } else { ")" };
        let deep = open.repeat(100_000) + "a" + &close.repeat(100_000);
        assert!(Regex::with_flags(&deep, "v").is_err(), "{open}");
    }
}
