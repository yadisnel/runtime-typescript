//! The addresses in a style sheet (045 FR-004): those of files of the project become the ones that the program serves.

use std::borrow::Cow;
use std::fmt::Write as _;

use crate::css::parser::{Body, Item, Problem, Rule, Sheet};
use crate::css::tokens::{Kind, Token, name_of};

/// An address in a sheet that leads to a file of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// What the sheet says, without quotes nor escapes.
    pub path: String,
    /// The first byte of its token.
    pub start: usize,
    /// The byte after the last.
    pub end: usize,
}

/// The functions that take the text of an address without `url(…)`.
const OF_ADDRESSES: [&str; 4] = ["url(", "src(", "image-set(", "-webkit-image-set("];
/// The function of a URL.
const URL: &str = "url(";

/// `sheet` with what `served` gives for each address of a file of the project; where it gives nothing, as it was.
#[must_use]
pub fn addressed<'a>(sheet: Sheet<'a>, served: &mut dyn FnMut(&Address) -> Option<String>) -> Sheet<'a> {
    Sheet { items: body(sheet.items, served) }
}

/// The `@import` of another site, each one a problem: the program serves all that its pages need.
#[must_use]
pub fn remote_imports(sheet: &Sheet<'_>) -> Vec<Problem> {
    let imports = sheet.items.iter().filter_map(|item| match item {
        Item::Rule(rule) if rule.is_at("import") => {
            rule.prelude.iter().find_map(|token| Some((token, address(token)?)))
        }
        _ => None,
    });
    let remote = imports.filter(|(_, path)| is_remote(path));
    remote
        .map(|(token, path)| Problem {
            message: format!("`{path}` is in another site; copy the sheet into the project"),
            start: token.start,
            end: token.start + token.text.len(),
        })
        .collect()
}

/// Whether `path` leads out of the program: it has a scheme or the name of a host.
pub(super) fn is_remote(path: &str) -> bool {
    let scheme = path.split_once(':').map(|(scheme, _)| scheme);
    let is_scheme = |text: &str| {
        text.starts_with(|c: char| c.is_ascii_alphabetic())
            && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    };
    path.starts_with("//") || scheme.is_some_and(is_scheme)
}

/// The address that a text or a `url(…)` without quotes has.
pub(super) fn address(token: &Token<'_>) -> Option<String> {
    let text = &*token.text;
    match token.kind {
        Kind::Text => Some(name_of(&without_ends_of_line(&text[1..text.len() - 1]))),
        Kind::Url => {
            let inner = text[URL.len()..text.len() - 1].trim_matches([' ', '\t', '\n', '\r', '\u{c}']);
            Some(name_of(inner))
        }
        _ => None,
    }
}

/// A text without the ends of line after a backslash, which are no part of it.
fn without_ends_of_line(text: &str) -> String {
    ["\\\r\n", "\\\n", "\\\r", "\\\u{c}"].iter().fold(text.to_owned(), |text, end| text.replace(end, ""))
}

fn body<'a>(items: Body<'a>, served: &mut dyn FnMut(&Address) -> Option<String>) -> Body<'a> {
    let item = |item| match item {
        Item::Declaration { name, value, is_important } => {
            Item::Declaration { name, value: tokens(value, false, served), is_important }
        }
        Item::Rule(Rule { at, prelude, body: inner }) => {
            let rule = Rule { at, prelude: Vec::new(), body: None };
            let prelude = tokens(prelude, rule.is_at("import"), served);
            Item::Rule(Rule { prelude, body: inner.map(|inner| body(inner, served)), ..rule })
        }
    };
    items.into_iter().map(item).collect()
}

/// `list` with its addresses changed; with `is_import` a text alone is one too.
fn tokens<'a>(
    list: Vec<Token<'a>>,
    is_import: bool,
    served: &mut dyn FnMut(&Address) -> Option<String>,
) -> Vec<Token<'a>> {
    // Whether each open bracket is of a function that takes addresses.
    let mut open = Vec::new();
    let change = |token: Token<'a>| {
        let takes_text = open.last().copied().unwrap_or(is_import);
        match token.kind {
            Kind::Function => open.push(OF_ADDRESSES.iter().any(|name| token.text.eq_ignore_ascii_case(name))),
            Kind::OpenRound | Kind::OpenSquare | Kind::OpenCurly => open.push(false),
            Kind::CloseRound | Kind::CloseSquare | Kind::CloseCurly => {
                open.pop();
            }
            Kind::Text if !takes_text => return token,
            _ => {}
        }
        let Some(path) = address(&token) else { return token };
        // `#name` is a part of the page.
        if path.is_empty() || path.starts_with('#') || is_remote(&path) {
            return token;
        }
        let found = served(&Address { path, start: token.start, end: token.start + token.text.len() });
        let Some(new) = found else { return token };
        let text = if token.kind == Kind::Url { url(&new) } else { quoted(&new) };
        Token { text: Cow::Owned(text), ..token }
    };
    list.into_iter().map(change).collect()
}

/// `address` as a token, without quotes when it can go so.
fn url(address: &str) -> String {
    let is_plain = |c: char| !c.is_whitespace() && !c.is_control() && !matches!(c, '"' | '\'' | '(' | ')' | '\\');
    if address.chars().all(is_plain) { format!("url({address})") } else { format!("url({})", quoted(address)) }
}

fn quoted(address: &str) -> String {
    let mut out = String::from("\"");
    for c in address.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => {
                let _ = write!(out, "\\{:x} ", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
