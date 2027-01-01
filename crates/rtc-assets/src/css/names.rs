//! The names of a CSS module (`css modules`): its classes and its `@keyframes` get a suffix of their own, so two
//! modules may have the same ones.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::css::parser::{Body, Item, Rule, Sheet};
use crate::css::tokens::{Kind, Token, name_of};
use crate::css::urls::address;

/// A CSS module with its own names.
#[derive(Debug, PartialEq, Eq)]
pub struct Scoped<'a> {
    /// Its rules, with the names that the pages have.
    pub sheet: Sheet<'a>,
    /// The name of each class in the pages, by the name in the sheet.
    pub classes: BTreeMap<String, String>,
}

/// The at-rules whose prelude has selectors.
const OF_SELECTORS: [&str; 1] = ["scope"];
/// The properties whose value may name an animation.
const OF_ANIMATIONS: [&str; 4] = ["animation", "animation-name", "-webkit-animation", "-webkit-animation-name"];
/// What keeps the names inside it as they are.
const GLOBAL: &str = "global(";

/// The module `sheet` with `_` and `suffix` after the names of its classes and its animations, except in `:global(…)`.
#[must_use]
pub fn scoped<'a>(sheet: Sheet<'a>, suffix: &str) -> Scoped<'a> {
    let mut animations = BTreeSet::new();
    find_animations(&sheet.items, &mut animations);
    let mut renaming = Renaming { suffix, animations, classes: BTreeMap::new() };
    let items = renaming.body(sheet.items);
    Scoped { sheet: Sheet { items }, classes: renaming.classes }
}

fn is_animation(rule: &Rule<'_>) -> bool {
    rule.is_at("keyframes") || rule.is_at("-webkit-keyframes")
}

fn find_animations(body: &Body<'_>, found: &mut BTreeSet<String>) {
    for item in body {
        let Item::Rule(rule) = item else { continue };
        if is_animation(rule) {
            found.extend(rule.prelude.iter().filter_map(animation));
        } else if let Some(body) = &rule.body {
            find_animations(body, found);
        }
    }
}

/// The name of an animation, which may be a text.
fn animation(token: &Token<'_>) -> Option<String> {
    if token.kind == Kind::Ident {
        Some(name_of(&token.text))
    } else {
        address(token).filter(|_| token.kind == Kind::Text)
    }
}

struct Renaming<'s> {
    suffix: &'s str,
    animations: BTreeSet<String>,
    classes: BTreeMap<String, String>,
}

impl Renaming<'_> {
    fn renamed<'a>(&self, name: &Token<'a>) -> Token<'a> {
        // A text ends in its quote.
        let end = name.text.len() - usize::from(name.kind == Kind::Text);
        let (own, quote) = name.text.split_at(end);
        Token { text: Cow::Owned(format!("{own}_{}{quote}", self.suffix)), ..*name }
    }

    fn body<'a>(&mut self, body: Body<'a>) -> Body<'a> {
        body.into_iter().map(|item| self.item(item)).collect()
    }

    fn item<'a>(&mut self, item: Item<'a>) -> Item<'a> {
        match item {
            Item::Declaration { name, value, is_important } => {
                let is_of_animations = OF_ANIMATIONS.iter().any(|property| name.text.eq_ignore_ascii_case(property));
                let value = if is_of_animations { self.animations(value) } else { value };
                Item::Declaration { name, value, is_important }
            }
            Item::Rule(Rule { at, prelude, body }) => {
                let rule = Rule { at, prelude: Vec::new(), body: None };
                if is_animation(&rule) {
                    return Item::Rule(Rule { prelude: self.animations(prelude), body, ..rule });
                }
                let has_selectors = rule.at.is_none() || OF_SELECTORS.iter().any(|name| rule.is_at(name));
                let prelude = if has_selectors { self.selectors(prelude) } else { prelude };
                Item::Rule(Rule { prelude, body: body.map(|body| self.body(body)), ..rule })
            }
        }
    }

    fn animations<'a>(&self, tokens: Vec<Token<'a>>) -> Vec<Token<'a>> {
        let is_own = |token: &Token<'_>| animation(token).is_some_and(|name| self.animations.contains(&name));
        tokens.into_iter().map(|token| if is_own(&token) { self.renamed(&token) } else { token }).collect()
    }

    fn selectors<'a>(&mut self, tokens: Vec<Token<'a>>) -> Vec<Token<'a>> {
        let mut out: Vec<Token<'a>> = Vec::with_capacity(tokens.len());
        // How many brackets are open since the one of `:global(`.
        let mut global = 0_usize;
        for token in tokens {
            if global > 0 {
                match token.kind {
                    Kind::Function | Kind::OpenRound => global += 1,
                    Kind::CloseRound => global -= 1,
                    _ => {}
                }
                if global > 0 {
                    out.push(token);
                }
                continue;
            }
            let before = out.last().map(|token| token.kind);
            if token.kind == Kind::Function && token.text == GLOBAL && before == Some(Kind::Colon) {
                out.pop();
                global = 1;
            } else if token.kind == Kind::Ident && before == Some(Kind::Delim(b'.')) {
                let renamed = self.renamed(&token);
                self.classes.insert(name_of(&token.text), name_of(&renamed.text));
                out.push(renamed);
            } else {
                out.push(token);
            }
        }
        out
    }
}
