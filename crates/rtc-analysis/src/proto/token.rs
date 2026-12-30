//! The words of a `.proto` file.

use super::Error;

/// What a word is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Token<'t> {
    /// A name or a keyword.
    Name(&'t str),
    /// An integer without its sign.
    Integer(u64),
    /// A number with decimals, which only options have.
    Decimal,
    /// What is between the quotes of a text, with its escapes as they are written.
    Text(&'t str),
    Mark(char),
    End,
}

/// The first word of `text` from `at` on, where it starts and where it ends.
pub(super) fn next(text: &str, at: usize) -> Result<(Token<'_>, usize, usize), Error> {
    let start = skip_space(text, at)?;
    let rest = &text[start..];
    let Some(first) = rest.chars().next() else { return Ok((Token::End, start, start)) };
    let (token, length) = match first {
        'a'..='z' | 'A'..='Z' | '_' => {
            let length = length_of(rest, |c| c.is_ascii_alphanumeric() || c == '_');
            (Token::Name(&rest[..length]), length)
        }
        '0'..='9' => number(rest, start)?,
        '"' | '\'' => {
            let length = quoted(rest, first).ok_or_else(|| Error::new(start, "this text has no end"))?;
            (Token::Text(&rest[1..length - 1]), length)
        }
        '{' | '}' | '[' | ']' | '(' | ')' | '<' | '>' | '=' | ';' | ',' | '.' | ':' | '-' | '+' | '/' => {
            (Token::Mark(first), 1)
        }
        _ => return Err(Error::new(start, "this character has no meaning here")),
    };
    Ok((token, start, start + length))
}

/// The place after the white space and the comments at `at`.
fn skip_space(text: &str, at: usize) -> Result<usize, Error> {
    let mut at = at;
    loop {
        let rest = &text[at..];
        let blank = length_of(rest, |c| c.is_ascii_whitespace() || c == '\u{b}');
        at += blank;
        let rest = &rest[blank..];
        if rest.starts_with("//") {
            at += length_of(rest, |c| c != '\n');
        } else if let Some(comment) = rest.strip_prefix("/*") {
            let end = comment.find("*/").ok_or_else(|| Error::new(at, "this comment has no end"))?;
            at += end + 4;
        } else {
            return Ok(at);
        }
    }
}

/// How many bytes the characters at the start of `text` that `holds` accepts take.
fn length_of(text: &str, holds: impl Fn(char) -> bool) -> usize {
    text.find(|c| !holds(c)).unwrap_or(text.len())
}

/// The length of the text at the start of `text`, with its quotes. A line ends it without one.
fn quoted(text: &str, quote: char) -> Option<usize> {
    let mut is_escaped = false;
    for (at, c) in text.char_indices().skip(1) {
        match c {
            '\n' => return None,
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            _ if c == quote => return Some(at + 1),
            _ => {}
        }
    }
    None
}

/// The number at the start of `text`: decimal, hexadecimal after `0x`, octal after `0`, or with decimals.
fn number(text: &str, at: usize) -> Result<(Token<'_>, usize), Error> {
    let wrong = || Error::new(at, "this is no number");
    let is_hex = text.starts_with("0x") || text.starts_with("0X");
    let length = length_of(text, |c| c.is_ascii_alphanumeric() || c == '.');
    let written = &text[..length];
    if !is_hex && written.contains(['.', 'e', 'E']) {
        let has_exponent = written.ends_with(['e', 'E']);
        let signed = usize::from(has_exponent && text[length..].starts_with(['+', '-']));
        let digits = if signed == 1 { length_of(&text[length + 1..], |c| c.is_ascii_digit()) } else { 0 };
        let whole = length + signed + digits;
        text[..whole].parse::<f64>().map_err(|_| wrong())?;
        return Ok((Token::Decimal, whole));
    }
    let (digits, radix) = match written.as_bytes() {
        [b'0', b'x' | b'X', ..] => (&written[2..], 16),
        [b'0', _, ..] => (&written[1..], 8),
        _ => (written, 10),
    };
    let value = u64::from_str_radix(digits, radix).map_err(|_| wrong())?;
    Ok((Token::Integer(value), length))
}
