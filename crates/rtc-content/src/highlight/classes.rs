//! The sets of characters of the expressions of Oniguruma, as those of ECMAScript with the flag `v`.

use std::fmt::Write as _;

/// The characters of a set by its POSIX name, for any text and for a text of ASCII.
const POSIX: [(&str, &str, &str); 13] = [
    ("alnum", r"\p{Alphabetic}\p{M}\p{Nd}", "0-9A-Za-z"),
    ("alpha", r"\p{Alphabetic}", "A-Za-z"),
    ("blank", r"\t\p{Zs}", r"\t\x20"),
    ("cntrl", r"\p{Cc}", r"\x00-\x1f\x7f"),
    ("digit", r"\p{Nd}", "0-9"),
    ("graph", r"[^\p{White_Space}\p{Cc}\p{Cs}\p{Cn}]", r"\x21-\x7e"),
    ("lower", r"\p{Lowercase}", "a-z"),
    ("print", r"[^\p{Cc}\p{Cs}\p{Cn}]", r"\x20-\x7e"),
    ("punct", r"\p{P}\p{S}", r"\x21-\x2f\x3a-\x40\x5b-\x60\x7b-\x7e"),
    ("space", r"\p{White_Space}", r"\t-\r\x20"),
    ("upper", r"\p{Uppercase}", "A-Z"),
    ("word", r"\p{L}\p{M}\p{N}\p{Pc}", "0-9A-Z_a-z"),
    ("xdigit", "0-9A-Fa-f", "0-9A-Fa-f"),
];

/// The set of a name of [`POSIX`], or of its other characters.
pub(super) fn posix(name: &str, is_other: bool, is_ascii: bool) -> Option<String> {
    let (_, any, ascii) = POSIX.iter().find(|(known, ..)| known.eq_ignore_ascii_case(name))?;
    Some(format!("[{}{}]", if is_other { "^" } else { "" }, if is_ascii { ascii } else { any }))
}

/// The set of an escape: `\w`, `\d`, `\s`, `\h` and those of the other characters.
pub(super) fn shorthand(letter: char, is_ascii: bool) -> Option<String> {
    let name = match letter.to_ascii_lowercase() {
        'w' => "word",
        'd' => "digit",
        's' => "space",
        'h' => "xdigit",
        _ => return None,
    };
    posix(name, letter.is_ascii_uppercase(), is_ascii)
}

/// The set of a property of Unicode, or a POSIX one with the syntax of a property.
pub(super) fn property(name: &str, is_other: bool, is_ascii: bool) -> String {
    let (name, is_other) = name.strip_prefix('^').map_or((name, is_other), |name| (name, !is_other));
    if let Some(set) = posix(name, is_other, is_ascii) {
        return set;
    }
    let letter = if is_other { 'P' } else { 'p' };
    format!("\\{letter}{{{name}}}")
}

/// A character as itself, in a set or out of one.
pub(super) fn literal(c: char) -> String {
    if c.is_ascii_alphanumeric() { c.to_string() } else { format!("\\u{{{:x}}}", u32::from(c)) }
}

/// A set that is being read.
#[derive(Debug, Default)]
pub(super) struct Set {
    /// The parts that `&&` has between them, but the last one.
    before: Vec<String>,
    last: String,
}

impl Set {
    pub fn add_range(&mut self, first: char, last: char) {
        // Writing to a string cannot fail.
        let _ = write!(self.last, "{}-{}", literal(first), literal(last));
    }

    pub fn add(&mut self, part: &str) {
        self.last.push_str(part);
    }

    /// What comes is another set, and only what both have counts.
    pub fn and(&mut self) {
        let last = std::mem::take(&mut self.last);
        self.before.push(last);
    }

    /// The set, or the one of the characters that it does not have.
    pub fn finish(self, is_other: bool) -> String {
        let sign = if is_other { "^" } else { "" };
        if self.before.is_empty() {
            return format!("[{sign}{}]", self.last);
        }
        let parts: Vec<String> = self.before.iter().chain([&self.last]).map(|part| format!("[{part}]")).collect();
        format!("[{sign}{}]", parts.join("&&"))
    }
}
