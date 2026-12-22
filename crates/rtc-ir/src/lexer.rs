//! The tokens of the text format (009 FR-002, `contracts/ir-text-format.md`).

use std::fmt::Display;

use crate::text::{Wtf8, is_name_char};

/// Why a text is not IR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The line, from 1.
    pub line: u32,
    /// What is wrong.
    pub message: String,
}

impl Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// A token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    /// A run of name characters: a name, a keyword or a number.
    Word(String),
    /// A text between quotes.
    Quoted(Wtf8),
    /// `->`.
    Arrow,
    /// Any other character.
    Punct(char),
    /// The end of the text.
    End,
}

impl Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Token::Word(word) => write!(f, "`{word}`"),
            Token::Quoted(text) => write!(f, "{}", crate::text::quote(text.code_points())),
            Token::Arrow => f.write_str("`->`"),
            Token::Punct(c) => write!(f, "`{c}`"),
            Token::End => f.write_str("the end"),
        }
    }
}

/// The tokens of `text`, each with its line, the end last.
pub(crate) fn tokens(text: &str) -> Result<Vec<(Token, u32)>, ParseError> {
    let mut out = Vec::new();
    let mut number = 1;
    for (line, line_text) in (1..).zip(text.lines()) {
        number = line;
        let mut rest = line_text.trim_start();
        while !rest.is_empty() && !rest.starts_with(';') {
            let (token, after) = token(rest).map_err(|message| ParseError { line, message })?;
            out.push((token, line));
            rest = after.trim_start();
        }
    }
    out.push((Token::End, number));
    Ok(out)
}

/// The first token of `text`, which is not empty, and what follows it.
fn token(text: &str) -> Result<(Token, &str), String> {
    if let Some(rest) = text.strip_prefix("->") {
        return Ok((Token::Arrow, rest));
    }
    if let Some(rest) = text.strip_prefix('"') {
        return quoted(rest);
    }
    let end = text.find(|c| !is_name_char(c)).unwrap_or(text.len());
    if end > 0 && !text.starts_with('@') {
        return Ok((Token::Word(text[..end].to_owned()), &text[end..]));
    }
    let mut chars = text.chars();
    let first = chars.next().unwrap_or_default();
    Ok((Token::Punct(first), chars.as_str()))
}

/// The text up to the closing quote.
fn quoted(text: &str) -> Result<(Token, &str), String> {
    const UNTERMINATED: &str = "the quotes are not closed";
    let mut points = Vec::new();
    let mut rest = text;
    loop {
        let mut chars = rest.chars();
        let c = chars.next().ok_or(UNTERMINATED)?;
        rest = chars.as_str();
        match c {
            '"' => return Ok((Token::Quoted(points.into_iter().collect()), rest)),
            '\\' => {
                let (point, after) = escape(rest)?;
                points.push(point);
                rest = after;
            }
            c => points.push(u32::from(c)),
        }
    }
}

/// The code point of the escape whose backslash is before `text`, and what follows it.
fn escape(text: &str) -> Result<(u32, &str), String> {
    if let Some((digits, rest)) = text.strip_prefix("u{").and_then(|t| t.split_once('}')) {
        let point = u32::from_str_radix(digits, 16).map_err(|_| format!("`\\u{{{digits}}}` is not a code point"))?;
        return Ok((point, rest));
    }
    let mut chars = text.chars();
    let point = match chars.next() {
        Some('n') => '\n',
        Some('r') => '\r',
        Some('t') => '\t',
        Some(c @ ('"' | '\\')) => c,
        other => return Err(format!("`\\{}` is not an escape", other.map_or_else(String::new, String::from))),
    };
    Ok((u32::from(point), chars.as_str()))
}

#[cfg(test)]
mod tests {
    use super::{Token, tokens};

    #[test]
    fn tokens_say_what_they_are() {
        let list = tokens("fn \"a\\n\" ->\n{").expect("tokens");
        let texts: Vec<String> = list.iter().map(|(t, _)| t.to_string()).collect();
        assert_eq!(texts, ["`fn`", "\"a\\n\"", "`->`", "`{`", "the end"]);
        assert_eq!(list.last(), Some(&(Token::End, 2)));
    }
}
