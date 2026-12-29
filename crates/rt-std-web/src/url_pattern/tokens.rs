//! The tokens of a pattern (URL Pattern Standard, section 2.1.2).

use rt_regex::is_name_character;

use super::Invalid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Open,
    Close,
    /// A regular expression, without its parentheses.
    Regexp,
    /// A name, without its colon.
    Name,
    Char,
    /// A character after a backslash, without the backslash.
    Escaped,
    /// `?` or `+`.
    Modifier,
    Asterisk,
    End,
    /// What a pattern cannot have in its place, which only a lenient reading gives.
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) kind: Kind,
    /// The place of its first character.
    pub(super) at: usize,
    pub(super) value: String,
}

/// What a reader does with a text that is no token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Policy {
    Strict,
    Lenient,
}

/// The characters of a token: where the next one begins, and the ends of its value.
struct Span {
    next: usize,
    value: (usize, usize),
}

/// The name after the colon in the place `at`.
fn name(input: &[char], at: usize) -> Option<Span> {
    let start = at + 1;
    let length = input[start..].iter().enumerate().take_while(|(place, c)| is_name_character(**c, *place == 0)).count();
    (length > 0).then_some(Span { next: start + length, value: (start, start + length) })
}

/// The regular expression after the parenthesis in the place `at`. Its groups do not capture.
fn regexp(input: &[char], at: usize) -> Option<Span> {
    let start = at + 1;
    let mut depth = 1;
    let mut place = start;
    while depth > 0 {
        let c = *input.get(place).filter(|c| c.is_ascii())?;
        match c {
            '?' if place == start => return None,
            '\\' => {
                input.get(place + 1).filter(|c| c.is_ascii())?;
                place += 1;
            }
            ')' => depth -= 1,
            '(' => {
                depth += 1;
                input.get(place + 1).filter(|c| **c == '?')?;
            }
            _ => {}
        }
        place += 1;
    }
    let end = place - 1;
    (end > start).then_some(Span { next: place, value: (start, end) })
}

/// Divides a pattern into its tokens, the last of which is the end.
pub(super) fn tokens(input: &[char], policy: Policy) -> Result<Vec<Token>, Invalid> {
    let mut list = Vec::new();
    let mut at = 0;
    while let Some(c) = input.get(at) {
        let one = Span { next: at + 1, value: (at, at + 1) };
        let (kind, span) = match c {
            '*' => (Kind::Asterisk, Some(one)),
            '+' | '?' => (Kind::Modifier, Some(one)),
            '{' => (Kind::Open, Some(one)),
            '}' => (Kind::Close, Some(one)),
            '\\' => {
                let escaped = input.get(at + 1).map(|_| Span { next: at + 2, value: (at + 1, at + 2) });
                (Kind::Escaped, escaped)
            }
            ':' => (Kind::Name, name(input, at)),
            '(' => (Kind::Regexp, regexp(input, at)),
            _ => (Kind::Char, Some(one)),
        };
        let (kind, span) = match span {
            Some(span) => (kind, span),
            None if policy == Policy::Strict => return Err(wrong(kind)),
            None => (Kind::Invalid, Span { next: at + 1, value: (at, at + 1) }),
        };
        list.push(Token { kind, at, value: input[span.value.0..span.value.1].iter().collect() });
        at = span.next;
    }
    list.push(Token { kind: Kind::End, at, value: String::new() });
    Ok(list)
}

const fn wrong(kind: Kind) -> Invalid {
    Invalid(match kind {
        Kind::Name => "A colon of the pattern has no name after it",
        Kind::Regexp => "A regular expression of the pattern is not complete",
        _ => "The pattern ends with a backslash",
    })
}
