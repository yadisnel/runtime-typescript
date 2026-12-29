//! crates: rt-std-lang, rt-std-text
//! The regular expressions of 019 FR-001 and 025 FR-003. The first byte chooses the flags, and a zero byte ends the
//! pattern and begins the text. The two engines find the same matches, which go forward inside the text, and an escaped
//! text matches itself.

use rt_std_lang::regexp::{Pattern, Text, escape};
use rt_std_text::regex::{Found, Regex};

const FLAGS: &[u8; 8] = b"dgimsuvy";
/// Where `u` and `v` are in [`FLAGS`], which a pattern cannot have together.
const UNICODE: u8 = 1 << 5;
const SETS: u8 = 1 << 6;
/// The longest text: some patterns take a time that grows with its square.
const MOST: usize = 256;

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let Some((chosen, rest)) = data.split_first() else { return };
    let chosen = if chosen & UNICODE != 0 { chosen & !SETS } else { *chosen };
    let flags: Vec<u8> = (0..8).filter(|at| chosen & (1 << at) != 0).map(|at| FLAGS[at]).collect();
    let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    let source = String::from_utf8_lossy(&rest[..end]);
    let text = String::from_utf8_lossy(rest.get(end + 1..).unwrap_or_default());
    let text: String = text.chars().take(MOST).collect();
    its_text(&text);
    let (regex, pattern) = (Regex::new(source.as_bytes(), &flags), Pattern::new(source.as_bytes(), &flags));
    assert_eq!(regex.is_ok(), pattern.is_ok(), "/{source}/ {flags:?}");
    if let (Ok(regex), Ok(pattern)) = (regex, pattern) {
        same_matches(&regex, &pattern, &text);
    }
}

/// An escaped text is a pattern that matches that text and all of it.
fn its_text(text: &str) {
    let own = Pattern::new(&escape(text.as_bytes()), b"u").expect("an escaped text is a pattern");
    let read = Text::new(text.as_bytes());
    if let Ok(found) = own.exec(&read, 0) {
        assert_eq!(found.map(|found| found.range), Some(0..read.len()), "{text:?}");
    }
}

/// Checks what `regex` finds in `text` against the matches of `pattern`, the engine without an automaton.
fn same_matches(regex: &Regex, pattern: &Pattern, text: &str) {
    let read = Text::new(text.as_bytes());
    let (mut wanted, mut at) = (Vec::new(), 0);
    loop {
        match pattern.exec(&read, at) {
            Ok(Some(found)) => {
                assert!(at <= found.range.start && found.range.end <= read.len(), "{pattern:?} {text:?}");
                at = if found.range.is_empty() { pattern.after(&read, found.range.end) } else { found.range.end };
                wanted.push(vec![Some(found.range)]);
            }
            Ok(None) => break,
            // It gave up: only an automaton reads every text.
            Err(_) => return,
        }
    }
    let Ok(found) = regex.matches(text.as_bytes(), 0, usize::MAX, false) else { return };
    assert_eq!(found, wanted, "{regex:?} {text:?}");
    assert_eq!(regex.test(text.as_bytes()).ok(), Some(!found.is_empty()), "{regex:?} {text:?}");
    if let Ok(same) = regex.replace(text.as_bytes(), b"$&", 0, usize::MAX) {
        assert_eq!(same, text.as_bytes(), "{regex:?}");
    }
    if let Ok(pieces) = regex.split(text.as_bytes(), usize::MAX) {
        inside(&pieces, read.len());
    }
}

/// Every place of `pieces` is inside a text of `length` units.
fn inside(pieces: &Found, length: usize) {
    assert!(pieces.iter().flatten().all(|piece| piece.start <= piece.end && piece.end <= length), "{pieces:?}");
}
