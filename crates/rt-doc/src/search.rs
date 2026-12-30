//! The search of the pages (062 FR-004): its index, which the generator makes, and the script that reads it. Both are in
//! one file that the pages load, since a page opened from a disk cannot fetch another file.

use rt_json_core::{Value, to_string};

use crate::comment::{Comment, with_links};
use crate::package::{Item, Package};
use crate::page::Pages;

const SCRIPT: &str = include_str!("search.js");

/// The file of the search.
#[must_use]
pub fn script(package: &Package, pages: &Pages) -> String {
    let mut entries = Vec::new();
    for module in &package.modules {
        let file = pages.file(&module.name);
        entries.push(entry([&module.name, "module", file, &plain(&Comment::of(&module.text))]));
        for item in module.items.iter().filter(|item| item.from.is_none()) {
            add(file, item, &mut entries);
        }
    }
    let index = to_string(&Value::Array(entries)).unwrap_or_default();
    format!("const index = {index};\n{SCRIPT}")
}

fn add(file: &str, item: &Item, entries: &mut Vec<Value>) {
    let place = format!("{file}#{}", item.name);
    entries.push(entry([&item.name, item.kind().unwrap_or_default(), &place, &plain(&item.comment)]));
    for member in &item.members {
        add(file, member, entries);
    }
}

/// The first sentence of a comment as the text that a result shows, without the marks of its code and of its links.
fn plain(comment: &Comment) -> String {
    let shown = |name: &str, shown: &str| if shown.is_empty() { name.to_owned() } else { shown.to_owned() };
    with_links(&comment.summary(), shown).replace('`', "")
}

fn entry(fields: [&str; 4]) -> Value {
    Value::Array(fields.map(Value::from).to_vec())
}
