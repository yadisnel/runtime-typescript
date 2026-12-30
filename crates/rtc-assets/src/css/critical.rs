//! The rules that a route may need for what it draws first (045 FR-005). A rule goes out only when no page of the route
//! can match it: what a selector asks for besides classes and elements counts as matched.

use std::collections::BTreeSet;

use crate::css::parser::{Body, Item, Rule, Sheet};
use crate::css::printer::printed;
use crate::css::tokens::{Kind, Token, name_of};

/// What the components of a route can write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Used {
    /// The classes, with the names of the pages.
    pub classes: BTreeSet<String>,
    /// The elements, in lower case.
    pub elements: BTreeSet<String>,
}

/// The elements of every page, which no component has to write.
const OF_EVERY_PAGE: [&str; 3] = ["html", "head", "body"];
/// The at-rules that only hold other rules.
const GROUPS: [&str; 6] = ["media", "supports", "layer", "container", "scope", "starting-style"];

/// The rules of `sheet` that a page with what `used` says can match, and the animations and fonts that those name.
#[must_use]
pub fn critical<'a>(sheet: &Sheet<'a>, used: &Used) -> Sheet<'a> {
    let mut named = String::new();
    let items = matched(&sheet.items, used);
    write_values(&items, &mut named);
    Sheet { items: with_what_is_named(items, &named) }
}

/// The classes that the selectors of `sheet` name.
#[must_use]
pub fn class_names(sheet: &Sheet<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    add_classes(&sheet.items, &mut names);
    names
}

fn add_classes(body: &Body<'_>, names: &mut BTreeSet<String>) {
    for item in body {
        let Item::Rule(rule) = item else { continue };
        let pairs = rule.prelude.windows(2).filter(|pair| {
            let is_class = pair[0].kind == Kind::Delim(b'.') && pair[1].kind == Kind::Ident;
            is_class && rule.at.is_none()
        });
        names.extend(pairs.map(|pair| name_of(&pair[1].text)));
        rule.body.iter().for_each(|body| add_classes(body, names));
    }
}

fn matched<'a>(body: &Body<'a>, used: &Used) -> Body<'a> {
    body.iter().filter_map(|item| matched_item(item, used)).collect()
}

fn matched_item<'a>(item: &Item<'a>, used: &Used) -> Option<Item<'a>> {
    let Item::Rule(rule) = item else { return Some(item.clone()) };
    if rule.at.is_some() {
        let Some(body) = rule.body.as_ref().filter(|_| GROUPS.iter().any(|name| rule.is_at(name))) else {
            return Some(item.clone());
        };
        let body = matched(body, used);
        // An empty layer still says its place among the others.
        let is_kept = !body.is_empty() || rule.is_at("layer");
        return is_kept.then(|| Item::Rule(Rule { body: Some(body), ..rule.clone() }));
    }
    if !rule.prelude.split(|token| token.kind == Kind::Comma).any(|part| may_match(part, used)) {
        return None;
    }
    let body = rule.body.as_ref().map(|body| matched(body, used));
    Some(Item::Rule(Rule { body, ..rule.clone() }))
}

/// Whether a page may match the selector `selector`. A comma inside brackets splits it too, and each part is then looked
/// at alone, which only lets more rules in.
fn may_match(selector: &[Token<'_>], used: &Used) -> bool {
    let mut depth = 0_usize;
    for (place, token) in selector.iter().enumerate() {
        match token.kind {
            Kind::Function | Kind::OpenRound | Kind::OpenSquare => depth += 1,
            Kind::CloseRound | Kind::CloseSquare => depth = depth.saturating_sub(1),
            Kind::Ident if depth == 0 => {
                let before = place.checked_sub(1).map(|place| selector[place].kind);
                let after = selector.get(place + 1).map(|token| token.kind);
                if !is_used(token, (before, after), used) {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// Whether a page has what the name `token` of a selector stands for, by the tokens beside it.
fn is_used(token: &Token<'_>, (before, after): (Option<Kind>, Option<Kind>), used: &Used) -> bool {
    match before {
        Some(Kind::Delim(b'.')) => used.classes.contains(&name_of(&token.text)),
        Some(Kind::Colon) => true,
        _ if after == Some(Kind::Delim(b'|')) => true,
        _ => {
            let name = name_of(&token.text).to_ascii_lowercase();
            OF_EVERY_PAGE.contains(&name.as_str()) || used.elements.contains(&name)
        }
    }
}

/// Writes in `out` the values of the declarations of `body`, one per line, except those of a font.
fn write_values(body: &Body<'_>, out: &mut String) {
    for item in body {
        match item {
            Item::Declaration { value, .. } => {
                out.push_str(&plain(value));
                out.push('\n');
            }
            Item::Rule(rule) if rule.is_at("font-face") => {}
            Item::Rule(rule) => rule.body.iter().for_each(|body| write_values(body, out)),
        }
    }
}

/// The text of a value without its quotes, in lower case.
fn plain(value: &[Token<'_>]) -> String {
    printed(value).replace(['"', '\''], "").to_ascii_lowercase()
}

/// `body` without the animations and the fonts whose name is not in `named`.
fn with_what_is_named<'a>(body: Body<'a>, named: &str) -> Body<'a> {
    let keep = |item: Item<'a>| match item {
        Item::Rule(rule) if !is_named(&rule, named) => None,
        Item::Rule(Rule { at, prelude, body }) => {
            Some(Item::Rule(Rule { at, prelude, body: body.map(|body| with_what_is_named(body, named)) }))
        }
        declaration @ Item::Declaration { .. } => Some(declaration),
    };
    body.into_iter().filter_map(keep).collect()
}

fn is_named(rule: &Rule<'_>, named: &str) -> bool {
    if rule.is_at("keyframes") || rule.is_at("-webkit-keyframes") {
        return named.contains(&plain(&rule.prelude));
    }
    if !rule.is_at("font-face") {
        return true;
    }
    let family = rule.body.iter().flatten().find_map(|item| match item {
        Item::Declaration { name, value, .. } if name.text.eq_ignore_ascii_case("font-family") => Some(plain(value)),
        _ => None,
    });
    family.is_some_and(|family| named.contains(&family))
}
