//! The ReDoS corpus of 056 (FR-009, SC-005): the analysis of a pattern says what the engine does with the text that
//! attacks it.

use std::path::Path;

use rt_regex::{BudgetedMatch, Flags, Regex, backtracks_exponentially, shape};

/// `regex.max_steps` of 056.
const MAX_STEPS: u64 = 1_000_000;
/// The pumps of an attack that goes past the limit.
const PUMPS: usize = 40;

/// A line of the corpus.
struct Attack {
    flags: String,
    pattern: String,
    start: String,
    pump: String,
    end: String,
}

impl Attack {
    fn text(&self, pumps: usize) -> String {
        let text = [self.start.as_str(), &self.pump.repeat(pumps), &self.end].concat();
        text.replace("\\n", "\n")
    }
}

fn corpus(name: &str) -> Vec<Attack> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/redos")
        .join(format!("{name}.txt"));
    let text = std::fs::read_to_string(path).expect("the corpus");
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    lines
        .map(|line| {
            let fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
            let [flags, pattern, start, pump, end] = fields.try_into().expect("five fields");
            Attack {
                flags: flags.replace('-', ""),
                pattern,
                start,
                pump,
                end,
            }
        })
        .collect()
}

fn exponential(attack: &Attack) -> bool {
    backtracks_exponentially(attack.pattern.chars().map(u32::from), attack.flags.as_str())
        .unwrap_or_else(|error| panic!("{}: {error}", attack.pattern))
}

/// Whether the engine goes past the limit with the text of the attack.
fn exhausts(attack: &Attack) -> bool {
    let regex = Regex::with_flags(&attack.pattern, attack.flags.as_str()).expect("a pattern");
    matches!(
        regex.find_from_budgeted(&attack.text(PUMPS), 0, MAX_STEPS),
        BudgetedMatch::BudgetExhausted
    )
}

#[test]
fn the_exponential_patterns_pass_the_limit_and_are_found() {
    let attacks = corpus("exponential");
    let quiet: Vec<_> = attacks
        .iter()
        .filter(|attack| !exhausts(attack))
        .map(|attack| &attack.pattern)
        .collect();
    assert!(quiet.is_empty(), "within the limit: {quiet:#?}");
    let missed: Vec<_> = attacks
        .iter()
        .filter(|attack| !exponential(attack))
        .map(|attack| &attack.pattern)
        .collect();
    assert!(missed.is_empty(), "not found: {missed:#?}");
}

#[test]
fn the_safe_patterns_stay_within_the_limit_and_are_not_found() {
    let attacks = corpus("safe");
    let slow: Vec<_> = attacks
        .iter()
        .filter(|attack| exhausts(attack))
        .map(|attack| &attack.pattern)
        .collect();
    assert!(slow.is_empty(), "past the limit: {slow:#?}");
    let wrong: Vec<_> = attacks
        .iter()
        .filter(|attack| exponential(attack))
        .map(|attack| &attack.pattern)
        .collect();
    assert!(wrong.is_empty(), "found: {wrong:#?}");
}

#[test]
fn a_pattern_past_the_size_of_the_analysis_is_not_judged() {
    let copies = "(?:a|b)".repeat(400);
    assert_eq!(
        backtracks_exponentially(copies.chars().map(u32::from), Flags::default()).ok(),
        Some(false)
    );
}

#[test]
fn a_long_loop_without_characters_ends_at_once() {
    for pattern in [
        "(?:^){1000000000}a",
        "(?:(?=(a+)+$)){0,1000000000}a",
        "(?:(?:\\b){9999999}){9999999}a",
    ] {
        let found = backtracks_exponentially(pattern.chars().map(u32::from), Flags::default());
        assert_eq!(found.ok(), Some(pattern.contains("a+")), "{pattern}");
    }
}

#[test]
fn a_pattern_has_no_tree_with_a_lookaround_or_a_reference() {
    let has_tree = |p: &str| {
        let tree = shape(p.chars().map(u32::from), Flags::default());
        tree.ok().map(|tree| tree.is_some())
    };
    for pattern in [
        "(a)\\1",
        "(?:b|(?<x>a)\\k<x>)+",
        "a(?=b)",
        "(?:(?<!a)b){2,3}",
    ] {
        assert_eq!(has_tree(pattern), Some(false), "{pattern}");
    }
    for pattern in ["(a+)+$", "[(?=a)]", "^a|\\bb"] {
        assert_eq!(has_tree(pattern), Some(true), "{pattern}");
    }
    assert_eq!(has_tree("(a"), None);
}

#[test]
fn a_pattern_with_a_syntax_error_gives_its_error() {
    assert!(backtracks_exponentially("(a".chars().map(u32::from), Flags::default()).is_err());
}
