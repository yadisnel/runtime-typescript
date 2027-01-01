//! The steps of an operation with many matches: each search may read all that is left of the text, so together they would
//! take the square of its length.

use rt_std_text::regex::{Failure, Regex};

/// Each search has steps enough for this text, and all of them together do not.
const LENGTH: usize = 60_000;

fn regex(source: &str) -> Regex {
    Regex::new(source.as_bytes(), b"").expect("a pattern")
}

#[test]
fn the_searches_of_an_operation_share_their_steps() {
    let text = "a".repeat(LENGTH);
    // The first one has no automaton and the second one has.
    for source in ["a(?=[^b]*(?:b|$))", "a[^b]*b|a"] {
        let regex = regex(source);
        assert!(regex.matches(text.as_bytes(), 0, 1, false).is_ok_and(|found| found.len() == 1), "{source}");
        assert_eq!(regex.matches(text.as_bytes(), 0, usize::MAX, false).err(), Some(Failure::Steps), "{source}");
        assert_eq!(regex.replace(text.as_bytes(), b"b", 0, usize::MAX).err(), Some(Failure::Steps), "{source}");
        assert_eq!(regex.split(text.as_bytes(), usize::MAX).err(), Some(Failure::Steps), "{source}");
    }
}

#[test]
fn many_matches_near_each_other_have_steps_enough() {
    let text = "ab,".repeat(LENGTH);
    for source in [",", r"(\w)(\w)(?=,)", r"\b\w+"] {
        let found = regex(source).matches(text.as_bytes(), 0, usize::MAX, true);
        assert_eq!(found.map(|found| found.len()), Ok(LENGTH), "{source}");
    }
}
