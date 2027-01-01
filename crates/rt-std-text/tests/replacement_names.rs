//! A replacement that a client wrote: names of groups that begin and do not end.

use rt_std_text::regex::Regex;

/// Reading the rest of the text for each name would take hours.
const NAMES: usize = 4_000_000;

#[test]
fn names_that_do_not_end_are_text() {
    let regex = Regex::new(b"(?<word>a)", b"").expect("a pattern");
    let replaced = |replacement: &str| regex.replace(b"a", replacement.as_bytes(), 0, 1).expect("few steps");
    assert_eq!(replaced("$<word>$<word>"), b"aa");
    assert_eq!(replaced("$<word>$<word"), b"a$<word");
    assert_eq!(replaced(">$<word"), b">$<word");
    let open = "$<".repeat(NAMES);
    assert!(replaced(&open) == open.as_bytes(), "another text for {NAMES} names");
}
