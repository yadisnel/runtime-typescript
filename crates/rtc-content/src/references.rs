//! The definitions of links, `[label]: address "title"`, and the parts that they share with the links of a text.

use std::collections::HashMap;

use crate::characters::{address, unescaped};

/// The longest label.
const MAX_LABEL: usize = 1000;
/// The most parentheses inside each other in an address.
const MAX_PARENTHESES: usize = 32;

/// The address of a link and its title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub href: String,
    pub title: Option<String>,
}

/// The definitions of a document by their label.
#[derive(Debug, Default)]
pub(crate) struct Definitions(HashMap<String, Target>);

impl Definitions {
    /// The target of a label, which is written between its brackets.
    pub fn get(&self, label: &str) -> Option<&Target> {
        self.0.get(&normal(label))
    }

    /// Takes the definitions that `text` starts with, and gives what is left.
    pub fn take<'t>(&mut self, text: &'t str) -> &'t str {
        let mut rest = text;
        while let Some((label, target, length)) = definition(rest) {
            self.0.entry(label).or_insert(target);
            rest = &rest[length..];
        }
        rest
    }
}

/// A label without its brackets, as the labels are compared.
pub(crate) fn normal(label: &str) -> String {
    let inside = label.strip_prefix('[').and_then(|label| label.strip_suffix(']')).unwrap_or(label);
    let words: Vec<&str> = inside.split_whitespace().collect();
    words.join(" ").to_lowercase().to_uppercase()
}

/// The bytes of the label that `text` starts with, brackets included.
pub(crate) fn label_length(text: &str) -> Option<usize> {
    let mut is_escaped = false;
    let inside = text.strip_prefix('[')?;
    for (at, byte) in inside.bytes().enumerate().take(MAX_LABEL) {
        match byte {
            _ if is_escaped => is_escaped = false,
            b'\\' => is_escaped = true,
            b'[' => return None,
            b']' => return Some(at + 2),
            _ => {}
        }
    }
    None
}

/// The bytes of the spaces that `text` starts with, with one end of a line at most.
pub(crate) fn spaces(text: &str) -> usize {
    let blank = |text: &str| text.bytes().take_while(|byte| matches!(byte, b' ' | b'\t')).count();
    let first = blank(text);
    if text[first..].starts_with('\n') { first + 1 + blank(&text[first + 1..]) } else { first }
}

/// The address that `text` starts with, and its bytes.
pub(crate) fn destination(text: &str) -> Option<(String, usize)> {
    let length = if let Some(inside) = text.strip_prefix('<') {
        let end = closing(inside, |byte| byte == b'>', |byte| matches!(byte, b'<' | b'\n'))?;
        return Some((address(&unescaped(&inside[..end])), end + 2));
    } else {
        plain_length(text)?
    };
    Some((address(&unescaped(&text[..length])), length))
}

/// The bytes of an address without `<` and `>`, whose parentheses are in pairs.
fn plain_length(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut is_escaped = false;
    let mut length = text.len();
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            _ if is_escaped && byte.is_ascii_punctuation() => is_escaped = false,
            b'\\' => is_escaped = true,
            b'(' if depth == MAX_PARENTHESES => return None,
            b'(' => depth += 1,
            b')' if depth == 0 => {
                length = at;
                break;
            }
            b')' => depth -= 1,
            _ if byte == b' ' || byte.is_ascii_control() => {
                length = at;
                break;
            }
            _ => is_escaped = false,
        }
    }
    (depth == 0 && (length > 0 || text.starts_with(')'))).then_some(length)
}

/// The byte of the first character that `is_end` and has no `\` before; none when one that is `wrong` comes first.
fn closing(text: &str, is_end: impl Fn(u8) -> bool, is_wrong: impl Fn(u8) -> bool) -> Option<usize> {
    let mut is_escaped = false;
    for (at, byte) in text.bytes().enumerate() {
        if is_escaped && byte.is_ascii_punctuation() {
            is_escaped = false;
        } else if is_end(byte) {
            return Some(at);
        } else if is_wrong(byte) {
            return None;
        } else {
            is_escaped = byte == b'\\';
        }
    }
    None
}

/// The title that `text` starts with, and its bytes.
pub(crate) fn title(text: &str) -> Option<(String, usize)> {
    let quote = text.bytes().next()?;
    let (end, wrong) = match quote {
        b'"' | b'\'' => (quote, None),
        b'(' => (b')', Some(b'(')),
        _ => return None,
    };
    let length = closing(&text[1..], |byte| byte == end, |byte| Some(byte) == wrong)?;
    Some((unescaped(&text[1..=length]), length + 2))
}

/// The bytes up to the end of the line, when only spaces are left in it.
fn line_end(text: &str) -> Option<usize> {
    let blank = text.bytes().take_while(|byte| matches!(byte, b' ' | b'\t')).count();
    match text[blank..].bytes().next() {
        None => Some(blank),
        Some(b'\n') => Some(blank + 1),
        Some(_) => None,
    }
}

/// The definition that `text` starts with: its label, its target and its bytes.
fn definition(text: &str) -> Option<(String, Target, usize)> {
    let label = label_length(text)?;
    let name = normal(&text[..label]);
    let start = label + usize::from(text[label..].starts_with(':'));
    if name.is_empty() || start == label {
        return None;
    }
    let start = start + spaces(&text[start..]);
    let (href, length) = destination(&text[start..])?;
    let after = start + length;
    let gap = spaces(&text[after..]);
    let titled = (gap > 0).then(|| title(&text[after + gap..])).flatten();
    let with_title = titled.and_then(|(title, length)| {
        let end = after + gap + length;
        Some((Some(title), end + line_end(&text[end..])?))
    });
    let (title, end) = with_title.or_else(|| Some((None, after + line_end(&text[after..])?)))?;
    Some((name, Target { href, title }, end))
}
