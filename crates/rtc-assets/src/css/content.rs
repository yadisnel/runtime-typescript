//! The texts that a sheet shows in the page, as `content: "→"` does, whose characters its fonts need.

use crate::css::parser::{Body, Item, Sheet};
use crate::css::urls::address;

/// The texts of the values of `sheet`, one after another. An address among them only adds characters that a font has.
#[must_use]
pub fn shown(sheet: &Sheet<'_>) -> String {
    let mut out = String::new();
    add(&sheet.items, &mut out);
    out
}

fn add(body: &Body<'_>, out: &mut String) {
    for item in body {
        match item {
            Item::Declaration { value, .. } => out.extend(value.iter().filter_map(address)),
            Item::Rule(rule) => rule.body.iter().for_each(|body| add(body, out)),
        }
    }
}
