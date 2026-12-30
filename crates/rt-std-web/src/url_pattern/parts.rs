//! The pieces of a pattern: fixed texts and groups (URL Pattern Standard, section 2.1).

use super::Invalid;
use super::tokens::{Kind, Policy, Token, tokens};
use super::write::segment;

/// Writes a fixed text as a URL would have it.
pub(super) type Canonical = fn(&str) -> Option<String>;

/// The regular expression of `*`.
pub(super) const WILDCARD: &str = ".*";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Options {
    /// What a named group does not pass over.
    pub(super) delimiter: Option<char>,
    /// The character that belongs to the group after it.
    pub(super) prefix: Option<char>,
}

impl Options {
    pub(super) const DEFAULT: Self = Self { delimiter: None, prefix: None };
    pub(super) const HOSTNAME: Self = Self { delimiter: Some('.'), prefix: None };
    pub(super) const PATHNAME: Self = Self { delimiter: Some('/'), prefix: Some('/') };

    /// Whether `text` is the character that belongs to the group after it.
    pub(super) fn is_prefix(self, text: &str) -> bool {
        self.prefix.is_some_and(|prefix| text.chars().eq([prefix]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Fixed,
    Regexp,
    /// Up to the next delimiter.
    Segment,
    Wildcard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Modifier {
    None,
    Optional,
    ZeroOrMore,
    OneOrMore,
}

impl Modifier {
    fn of(token: Option<&Token>) -> Self {
        match token.map(|token| token.value.as_str()) {
            Some("?") => Self::Optional,
            Some("*") => Self::ZeroOrMore,
            Some("+") => Self::OneOrMore,
            _ => Self::None,
        }
    }

    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Optional => "?",
            Self::ZeroOrMore => "*",
            Self::OneOrMore => "+",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) kind: Type,
    /// The fixed text, or the regular expression that the pattern writes.
    pub(super) value: String,
    pub(super) modifier: Modifier,
    /// The name of a group, which is a number when the pattern gives none.
    pub(super) name: String,
    pub(super) prefix: String,
    pub(super) suffix: String,
}

impl Part {
    /// Whether the pattern gives the name.
    pub(super) fn has_own_name(&self) -> bool {
        !self.name.starts_with(|c: char| c.is_ascii_digit())
    }
}

/// The tokens of a group.
struct Group<'a> {
    prefix: String,
    name: Option<&'a Token>,
    matcher: Option<&'a Token>,
    suffix: String,
    modifier: Modifier,
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    canonical: Canonical,
    segment: String,
    parts: Vec<Part>,
    /// The fixed text that is not a part yet.
    pending: String,
    /// The name of the next group without one.
    next_name: u32,
}

/// Reads a pattern.
pub(super) fn parse(input: &str, options: Options, canonical: Canonical) -> Result<Vec<Part>, Invalid> {
    let input: Vec<char> = input.chars().collect();
    let parser = Parser {
        tokens: &tokens(&input, Policy::Strict)?,
        at: 0,
        canonical,
        segment: segment(options),
        parts: Vec::new(),
        pending: String::new(),
        next_name: 0,
    };
    parser.run(options)
}

impl<'a> Parser<'a> {
    fn run(mut self, options: Options) -> Result<Vec<Part>, Invalid> {
        while self.at < self.tokens.len() {
            let char = self.take(Kind::Char);
            let name = self.take(Kind::Name);
            let matcher = self.matcher(name);
            if name.is_some() || matcher.is_some() {
                let mut prefix = char.map(|token| token.value.clone()).unwrap_or_default();
                if !options.is_prefix(&prefix) {
                    self.pending.push_str(&std::mem::take(&mut prefix));
                }
                self.end_text()?;
                let modifier = self.modifier();
                self.add(Group { prefix, name, matcher, suffix: String::new(), modifier })?;
                continue;
            }
            if let Some(fixed) = char.or_else(|| self.take(Kind::Escaped)) {
                self.pending.push_str(&fixed.value);
                continue;
            }
            if self.take(Kind::Open).is_some() {
                let prefix = self.text();
                let name = self.take(Kind::Name);
                let matcher = self.matcher(name);
                let suffix = self.text();
                self.take(Kind::Close).ok_or(Invalid("A group of the pattern has no closing brace"))?;
                let modifier = self.modifier();
                self.add(Group { prefix, name, matcher, suffix, modifier })?;
                continue;
            }
            self.end_text()?;
            self.take(Kind::End).ok_or(Invalid("The pattern has a modifier or a brace out of its place"))?;
        }
        Ok(self.parts)
    }

    fn take(&mut self, kind: Kind) -> Option<&'a Token> {
        let token = self.tokens.get(self.at).filter(|token| token.kind == kind)?;
        self.at += 1;
        Some(token)
    }

    fn matcher(&mut self, name: Option<&Token>) -> Option<&'a Token> {
        let regexp = self.take(Kind::Regexp);
        if name.is_some() { regexp } else { regexp.or_else(|| self.take(Kind::Asterisk)) }
    }

    fn modifier(&mut self) -> Modifier {
        Modifier::of(self.take(Kind::Modifier).or_else(|| self.take(Kind::Asterisk)))
    }

    /// The fixed text up to the next token of another kind.
    fn text(&mut self) -> String {
        let mut text = String::new();
        while let Some(token) = self.take(Kind::Char).or_else(|| self.take(Kind::Escaped)) {
            text.push_str(&token.value);
        }
        text
    }

    fn canonical(&self, text: &str) -> Result<String, Invalid> {
        (self.canonical)(text).ok_or(Invalid("A text of the pattern cannot be in its part of a URL"))
    }

    fn end_text(&mut self) -> Result<(), Invalid> {
        let text = std::mem::take(&mut self.pending);
        self.add_text(&text, Modifier::None)
    }

    fn add_text(&mut self, text: &str, modifier: Modifier) -> Result<(), Invalid> {
        if text.is_empty() {
            return Ok(());
        }
        let value = self.canonical(text)?;
        let (name, prefix, suffix) = (String::new(), String::new(), String::new());
        self.parts.push(Part { kind: Type::Fixed, value, modifier, name, prefix, suffix });
        Ok(())
    }

    fn add(&mut self, group: Group<'_>) -> Result<(), Invalid> {
        let Group { prefix, name, matcher, suffix, modifier } = group;
        if name.is_none() && matcher.is_none() {
            if modifier == Modifier::None {
                self.pending.push_str(&prefix);
                return Ok(());
            }
            self.end_text()?;
            return self.add_text(&prefix, modifier);
        }
        self.end_text()?;
        let regex = match matcher {
            None => self.segment.as_str(),
            Some(token) if token.kind == Kind::Asterisk => WILDCARD,
            Some(token) => token.value.as_str(),
        };
        let (kind, value) = if regex == self.segment {
            (Type::Segment, String::new())
        } else if regex == WILDCARD {
            (Type::Wildcard, String::new())
        } else {
            (Type::Regexp, regex.to_owned())
        };
        let name = name.map_or_else(
            || {
                self.next_name += 1;
                (self.next_name - 1).to_string()
            },
            |token| token.value.clone(),
        );
        if self.parts.iter().any(|part| part.name == name) {
            return Err(Invalid("Two groups of the pattern have the same name"));
        }
        let (prefix, suffix) = (self.canonical(&prefix)?, self.canonical(&suffix)?);
        self.parts.push(Part { kind, value, modifier, name, prefix, suffix });
        Ok(())
    }
}
