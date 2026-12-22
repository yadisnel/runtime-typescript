//! What makes a text not be JSON, and where.

use std::fmt;

/// Why a text is not JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Bytes that are not UTF-8.
    Utf8,
    /// A text of 4 GiB or more, whose positions do not fit in the index.
    TooLong,
    /// The text ends inside a value.
    End,
    /// A byte that no value can have there.
    Unexpected,
    /// A string without its closing quote.
    OpenString,
    /// A control character inside a string.
    Control,
    /// An escape sequence that JSON does not have.
    Escape,
    /// A number that JSON does not write that way.
    Number,
    /// More levels of arrays and objects than [`crate::MAX_DEPTH`].
    Depth,
    /// Something after the value.
    Trailing,
}

impl Problem {
    /// The `code` of the `SyntaxError` that rt throws.
    pub fn code(self) -> &'static str {
        match self {
            Self::Utf8 => "ERR_JSON_UTF8",
            Self::Depth => "ERR_JSON_DEPTH",
            _ => "ERR_JSON_SYNTAX",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Utf8 => "the text is not valid UTF-8",
            Self::TooLong => "the text has 4 GiB or more",
            Self::End => "the text ends before the value does",
            Self::Unexpected => "unexpected character",
            Self::OpenString => "the string has no closing quote",
            Self::Control => "a control character inside a string must be escaped",
            Self::Escape => "unknown escape sequence",
            Self::Number => "malformed number",
            Self::Depth => "more than 512 levels of nesting",
            Self::Trailing => "unexpected character after the value",
        })
    }
}

/// A text that is not JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// What is wrong.
    pub problem: Problem,
    /// The byte where it is.
    pub at: usize,
}

impl SyntaxError {
    pub(crate) fn new(problem: Problem, at: usize) -> Self {
        Self { problem, at }
    }

    /// The line and the column of the error in `text`, from 1. The column counts UTF-16 units, as the positions of a
    /// string in JavaScript, and a line ends with `\n`, `\r\n` or `\r`.
    pub fn line_and_column(&self, text: &[u8]) -> (usize, usize) {
        let before = &text[..self.at.min(text.len())];
        let ends = |(i, b): (usize, &u8)| *b == b'\n' || (*b == b'\r' && text.get(i + 1) != Some(&b'\n'));
        let line = 1 + before.iter().enumerate().filter(|&end| ends(end)).count();
        let start = before.iter().enumerate().rposition(ends).map_or(0, |i| i + 1);
        // A character has one unit, or two when it takes four bytes; the bytes that continue one add none.
        let units = |b: &u8| match b {
            0x80..=0xbf => 0,
            0xf0..=0xff => 2,
            _ => 1,
        };
        (line, 1 + before[start..].iter().map(units).sum::<usize>())
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (byte {})", self.problem, self.at)
    }
}

impl std::error::Error for SyntaxError {}
