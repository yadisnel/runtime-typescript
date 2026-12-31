//! The rules of a style sheet (CSS Syntax Level 3, section 5, with the nesting of CSS Nesting). A browser drops in silence
//! what it does not understand; here it is a problem of the build.

use crate::css::tokens::{Kind, Token, tokens};

/// How many blocks may be one inside another.
const DEEPEST: usize = 64;

/// A style sheet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sheet<'a> {
    /// Its rules.
    pub items: Body<'a>,
}

/// What a sheet or a block has, in order.
pub type Body<'a> = Vec<Item<'a>>;

/// A part of a sheet or of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item<'a> {
    /// `name: value`, with or without `!important`.
    Declaration {
        /// The property.
        name: Token<'a>,
        /// What comes after its `:`.
        value: Vec<Token<'a>>,
        /// Whether `!important` ends it.
        is_important: bool,
    },
    /// A rule.
    Rule(Rule<'a>),
}

/// A rule: its `@name` if it has one, what comes before its block and its block, which an at-rule may not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule<'a> {
    /// Its `@name`.
    pub at: Option<Token<'a>>,
    /// Its selectors, or what the at-rule asks for.
    pub prelude: Vec<Token<'a>>,
    /// What is between its braces.
    pub body: Option<Body<'a>>,
}

impl Rule<'_> {
    /// Whether it is the at-rule `name`, which is in lower case.
    #[must_use]
    pub fn is_at(&self, name: &str) -> bool {
        self.at.as_ref().is_some_and(|at| at.text[1..].eq_ignore_ascii_case(name))
    }
}

/// What is wrong in a sheet, and the bytes where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// What is wrong.
    pub message: String,
    /// The first byte.
    pub start: usize,
    /// The byte after the last.
    pub end: usize,
}

/// The rules of a sheet.
///
/// # Errors
///
/// Every problem of the sheet, in order.
pub fn parse(source: &str) -> Result<Sheet<'_>, Vec<Problem>> {
    let all = tokens(source);
    let mut problems: Vec<Problem> = all.iter().filter(|token| token.kind == Kind::Broken).map(broken).collect();
    if !problems.is_empty() {
        return Err(problems);
    }
    let tokens = all.into_iter().filter(|token| token.kind != Kind::Comment).collect();
    let mut parser = Parser { tokens, at: 0, end: source.len(), problems: Vec::new() };
    let items = parser.items(0);
    problems.append(&mut parser.problems);
    if problems.is_empty() { Ok(Sheet { items }) } else { Err(problems) }
}

fn broken(token: &Token<'_>) -> Problem {
    let what = match token.text.as_bytes() {
        [b'/', ..] => "This comment has no `*/`",
        [b'\\', ..] => "This `\\` escapes nothing",
        [b'"' | b'\'', ..] => "This text does not end in its line",
        _ => "This URL needs quotes",
    };
    problem(what, token)
}

fn problem(message: &str, token: &Token<'_>) -> Problem {
    Problem { message: message.to_owned(), start: token.start, end: token.start + token.text.len() }
}

/// The problem of a `:global` or a `:local` that other tools take and no browser does.
fn of_other_tools(pair: &[Token<'_>]) -> Option<Problem> {
    let [colon, name] = pair else { return None };
    let message = match (colon.kind, &*name.text) {
        (Kind::Colon, "global") => "`:global` takes what it leaves as it is between brackets: `:global(.name)`",
        (Kind::Colon, "local" | "local(") => "The classes of a module are its own without `:local`",
        _ => return None,
    };
    Some(problem(message, name))
}

/// What closes `open`; nothing when it opens nothing.
const fn closing(open: Kind) -> Option<Kind> {
    match open {
        Kind::Function | Kind::OpenRound => Some(Kind::CloseRound),
        Kind::OpenSquare => Some(Kind::CloseSquare),
        Kind::OpenCurly => Some(Kind::CloseCurly),
        _ => None,
    }
}

/// `tokens` without the spaces at its ends.
fn trimmed(mut tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    while tokens.last().is_some_and(|token| token.kind == Kind::Space) {
        tokens.pop();
    }
    let spaces = tokens.iter().take_while(|token| token.kind == Kind::Space).count();
    tokens.drain(..spaces);
    tokens
}

/// Takes `!important` out of the end of a value.
fn take_important(value: &mut Vec<Token<'_>>) -> bool {
    let is_word =
        value.last().is_some_and(|last| last.kind == Kind::Ident && last.text.eq_ignore_ascii_case("important"));
    let before = value.iter().rev().skip(1).position(|token| token.kind != Kind::Space);
    let at = before.map(|spaces| value.len() - 2 - spaces).filter(|at| value[*at].kind == Kind::Delim(b'!'));
    let Some(at) = at.filter(|_| is_word) else { return false };
    value.truncate(at);
    true
}

struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    at: usize,
    /// Where the sheet ends.
    end: usize,
    problems: Vec<Problem>,
}

impl<'a> Parser<'a> {
    fn kind(&self) -> Option<Kind> {
        self.tokens.get(self.at).map(|token| token.kind)
    }

    fn skip_spaces(&mut self) {
        while self.kind() == Some(Kind::Space) {
            self.at += 1;
        }
    }

    /// Notes a problem at the token that comes, or at the end of the sheet.
    fn wrong(&mut self, message: &str) {
        let here = self.tokens.get(self.at).map(|token| problem(message, token));
        let end = Problem { message: message.to_owned(), start: self.end, end: self.end };
        self.problems.push(here.unwrap_or(end));
    }

    /// What a block has up to its `}`, or what the sheet has when no block is open.
    fn items(&mut self, depth: usize) -> Body<'a> {
        let mut items = Vec::new();
        while let Some(kind) = self.kind() {
            match kind {
                Kind::Space | Kind::Semicolon | Kind::Html => self.at += 1,
                Kind::CloseCurly if depth > 0 => {
                    self.at += 1;
                    return items;
                }
                Kind::CloseCurly => {
                    self.wrong("This `}` closes nothing");
                    self.at += 1;
                }
                Kind::At => {
                    let at = self.tokens[self.at].clone();
                    self.at += 1;
                    items.extend(self.rule(Some(at), depth).map(Item::Rule));
                }
                _ => {
                    let declaration = if depth > 0 { self.declaration() } else { None };
                    let item = declaration.or_else(|| self.rule(None, depth).map(Item::Rule));
                    items.extend(item);
                }
            }
        }
        if depth > 0 {
            self.wrong("A block has no `}`");
        }
        items
    }

    /// The tokens up to one of the kind `stop`, or to the `}` or the `;` of the block, that is not inside brackets.
    fn until(&mut self, stop: Kind) -> Vec<Token<'a>> {
        let mut found = Vec::new();
        let mut open = Vec::new();
        while let Some(token) = self.tokens.get(self.at) {
            let kind = token.kind;
            if open.is_empty() && (kind == stop || matches!(kind, Kind::CloseCurly | Kind::Semicolon)) {
                break;
            }
            if let Some(close) = closing(kind) {
                open.push(close);
            } else if matches!(kind, Kind::CloseRound | Kind::CloseSquare | Kind::CloseCurly)
                && open.pop() != Some(kind)
            {
                self.wrong("This bracket does not close the last open one");
                break;
            }
            found.push(token.clone());
            self.at += 1;
        }
        if self.kind().is_none() && !open.is_empty() {
            self.wrong("A bracket is not closed");
        }
        trimmed(found)
    }

    /// The declaration that comes; nothing when it is a rule, as `a:hover { … }`.
    fn declaration(&mut self) -> Option<Item<'a>> {
        let start = self.at;
        let noted = self.problems.len();
        let name = self.tokens[start].clone();
        if name.kind != Kind::Ident {
            return None;
        }
        self.at += 1;
        self.skip_spaces();
        if self.kind() != Some(Kind::Colon) {
            self.at = start;
            return None;
        }
        self.at += 1;
        if name.text.eq_ignore_ascii_case("composes") {
            self.problems.push(problem("No browser reads `composes`: give the element both classes", &name));
        }
        let mut value = self.until(Kind::Semicolon);
        let is_custom = name.text.starts_with("--");
        if !is_custom && value.iter().any(|token| token.kind == Kind::OpenCurly) {
            self.at = start;
            self.problems.truncate(noted);
            return None;
        }
        let is_important = take_important(&mut value);
        let value = trimmed(value);
        if value.is_empty() && !is_custom {
            self.problems.push(problem("This property has no value", &name));
        }
        Some(Item::Declaration { name, value, is_important })
    }

    /// The rule that comes, after its `@name`.
    fn rule(&mut self, at: Option<Token<'a>>, depth: usize) -> Option<Rule<'a>> {
        let start = self.at;
        let prelude = self.until(Kind::OpenCurly);
        if at.is_none() {
            self.problems.extend(prelude.windows(2).filter_map(of_other_tools));
        }
        if self.kind() == Some(Kind::OpenCurly) {
            if depth == DEEPEST {
                self.wrong("There are too many blocks one inside another");
                self.at = self.tokens.len();
                return None;
            }
            self.at += 1;
            let body = self.items(depth + 1);
            return Some(Rule { at, prelude, body: Some(body) });
        }
        if at.is_some() {
            return Some(Rule { at, prelude, body: None });
        }
        let end = std::mem::replace(&mut self.at, start);
        self.wrong("This is neither a declaration nor a rule");
        // A bracket that closes nothing stops both.
        self.at = end.max(start + 1);
        None
    }
}
