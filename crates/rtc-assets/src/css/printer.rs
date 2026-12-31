//! The shortest text of a sheet that means the same.

use std::borrow::Cow;

use crate::css::parser::{Body, Item, Rule, Sheet};
use crate::css::tokens::{Kind, Token};

/// The rules that count also when they are empty: a layer keeps its place among the others, and an animation that changes
/// nothing tells the page when it starts.
const KEPT_WHEN_EMPTY: [&str; 3] = ["layer", "keyframes", "-webkit-keyframes"];

/// Where some tokens are, which says what spaces they need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Selector,
    /// What comes after the name of an at-rule.
    Query,
    Value,
    /// The value of a custom property, whose text a program may read.
    Custom,
}

/// The shortest text of `sheet`.
#[must_use]
pub fn print(sheet: &Sheet<'_>) -> String {
    let mut out = String::new();
    write_body(&mut out, &sheet.items);
    out
}

/// The shortest text of some tokens, as a value has them.
#[must_use]
pub fn printed(tokens: &[Token<'_>]) -> String {
    let mut out = String::new();
    write_tokens(&mut out, tokens, Place::Value);
    out
}

fn is_dropped(item: &Item<'_>) -> bool {
    let Item::Rule(rule) = item else { return false };
    let is_kept = KEPT_WHEN_EMPTY.iter().any(|name| rule.is_at(name));
    rule.is_at("charset") || !is_kept && rule.body.as_ref().is_some_and(|body| body.iter().all(is_dropped))
}

fn write_body(out: &mut String, body: &Body<'_>) {
    let mut needs_end = false;
    for item in body.iter().filter(|item| !is_dropped(item)) {
        if needs_end {
            out.push(';');
        }
        needs_end = match item {
            Item::Declaration { name, value, is_important } => {
                write_declaration(out, name, value, *is_important);
                true
            }
            Item::Rule(rule) => write_rule(out, rule),
        };
    }
    // A rule without a block at the end of the sheet or of a block needs no `;` either.
}

fn write_declaration(out: &mut String, name: &Token<'_>, value: &[Token<'_>], is_important: bool) {
    let is_custom = name.text.starts_with("--");
    out.push_str(&if is_custom { Cow::Borrowed(&*name.text) } else { Cow::Owned(name.text.to_ascii_lowercase()) });
    out.push(':');
    if is_custom && value.is_empty() {
        out.push(' ');
    }
    write_tokens(out, value, if is_custom { Place::Custom } else { Place::Value });
    if is_important {
        out.push_str("!important");
    }
}

/// Writes a rule and says whether what comes next needs a `;` before.
fn write_rule(out: &mut String, rule: &Rule<'_>) -> bool {
    let place = if rule.at.is_some() { Place::Query } else { Place::Selector };
    if let Some(at) = &rule.at {
        out.push_str(&at.text);
        // `@media (…)` with no space would be a call for some browsers.
        if !rule.prelude.is_empty() {
            write_space(out);
        }
    }
    write_tokens(out, &rule.prelude, place);
    let Some(body) = &rule.body else { return true };
    out.push('{');
    write_body(out, body);
    out.push('}');
    false
}

fn write_tokens(out: &mut String, tokens: &[Token<'_>], place: Place) {
    let mut before: Option<&Token<'_>> = None;
    let mut has_space = false;
    let mut brackets = Vec::new();
    for token in tokens {
        if token.kind == Kind::Space {
            has_space = true;
            continue;
        }
        if let Some(before) = before {
            if has_space && !is_free(before.kind, token.kind, place, brackets.last() == Some(&true)) {
                write_space(out);
            } else if joins(before.kind, token.kind) {
                out.push_str("/**/");
            }
        }
        match token.kind {
            // Between these a `+` of a selector is part of a formula: `:nth-child(2n + 1)`.
            Kind::Function => brackets.push(true),
            Kind::OpenRound | Kind::OpenSquare | Kind::OpenCurly => brackets.push(false),
            Kind::CloseRound | Kind::CloseSquare | Kind::CloseCurly => {
                brackets.pop();
            }
            _ => {}
        }
        out.push_str(&shortest(token, place));
        before = Some(token);
        has_space = false;
    }
}

/// Writes a space that stays one: the first after the digits of an escape is part of it.
fn write_space(out: &mut String) {
    let digits = out.bytes().rev().take_while(u8::is_ascii_hexdigit).count();
    let slashes = out[..out.len() - digits].bytes().rev().take_while(|byte| *byte == b'\\').count();
    out.push_str(if digits > 0 && slashes % 2 == 1 { "  " } else { " " });
}

/// Whether the space between two tokens means nothing.
fn is_free(before: Kind, after: Kind, place: Place, is_in_call: bool) -> bool {
    if place == Place::Custom {
        return false;
    }
    let opens = matches!(before, Kind::OpenRound | Kind::Function | Kind::OpenSquare | Kind::Comma | Kind::OpenCurly);
    let closes = matches!(after, Kind::CloseRound | Kind::CloseSquare | Kind::Comma | Kind::CloseCurly);
    if opens || closes {
        return true;
    }
    let is_one_of = |signs: &[u8]| {
        let is_sign = |kind| matches!(kind, Kind::Delim(byte) if signs.contains(&byte));
        is_sign(before) || is_sign(after)
    };
    match place {
        // In a formula `+` stays apart only from what it would join.
        Place::Selector => is_one_of(b">~=|^$") || !is_in_call && is_one_of(b"+"),
        // Before a `:` it may be the one of a selector, as in `@scope (.a :hover)`.
        Place::Query => before == Kind::Colon || is_one_of(b"<>="),
        Place::Value => is_one_of(b"/!"),
        Place::Custom => false,
    }
}

/// Whether two tokens would be read as others without something between them (CSS Syntax Level 3, section 9).
const fn joins(before: Kind, after: Kind) -> bool {
    let is_name = matches!(after, Kind::Ident | Kind::Function | Kind::Url);
    let is_number = matches!(after, Kind::Number | Kind::Percentage | Kind::Dimension);
    let is_dash = matches!(after, Kind::Delim(b'-'));
    match before {
        Kind::Ident => is_name || is_number || is_dash || matches!(after, Kind::OpenRound),
        Kind::At | Kind::Hash | Kind::Dimension | Kind::Delim(b'#' | b'-') => is_name || is_number || is_dash,
        Kind::Number => is_name || is_number || matches!(after, Kind::Delim(b'%')),
        Kind::Delim(b'@') => is_name || is_dash,
        Kind::Delim(b'.' | b'+') => is_number,
        Kind::Delim(b'/') => matches!(after, Kind::Delim(b'*')),
        _ => false,
    }
}

/// The shortest text of a token.
fn shortest<'t>(token: &'t Token<'_>, place: Place) -> Cow<'t, str> {
    let text = &*token.text;
    match token.kind {
        Kind::Number | Kind::Percentage | Kind::Dimension if place != Place::Custom => shortest_number(text),
        Kind::Hash if place == Place::Value => shortest_colour(text),
        _ => Cow::Borrowed(text),
    }
}

/// A number without the zeros that say nothing: `0.50em` is `.5em`.
fn shortest_number(text: &str) -> Cow<'_, str> {
    let digits = text.trim_start_matches(['+', '-']);
    let sign = &text[..text.len() - digits.len()];
    let length = digits.bytes().take_while(|byte| byte.is_ascii_digit() || *byte == b'.').count();
    let (number, unit) = digits.split_at(length);
    let Some((whole, fraction)) = number.split_once('.') else { return Cow::Borrowed(text) };
    let whole = whole.trim_start_matches('0');
    let fraction = fraction.trim_end_matches('0');
    let dot = if fraction.is_empty() { "" } else { "." };
    let zero = if whole.is_empty() && fraction.is_empty() { "0" } else { "" };
    Cow::Owned(format!("{sign}{whole}{zero}{dot}{fraction}{unit}"))
}

/// A colour with one digit for each two when they are equal: `#FFCC00` is `#fc0`.
fn shortest_colour(text: &str) -> Cow<'_, str> {
    let digits = &text.as_bytes()[1..];
    if !digits.iter().all(u8::is_ascii_hexdigit) || !matches!(digits.len(), 3 | 4 | 6 | 8) {
        return Cow::Borrowed(text);
    }
    let lower = text.to_ascii_lowercase();
    let is_double = digits.len() >= 6 && lower.as_bytes()[1..].chunks(2).all(|pair| pair[0] == pair[1]);
    if is_double {
        Cow::Owned(format!("#{}", lower[1..].chars().step_by(2).collect::<String>()))
    } else {
        Cow::Owned(lower)
    }
}
