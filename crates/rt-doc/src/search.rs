//! The search of the pages (062 FR-004): its index, which the generator makes, and the script that reads it. Both are in
//! one file that the pages load, since a page opened from a disk cannot fetch another file.

use rt_json_core::{Value, to_string};

use crate::package::{Item, Package};
use crate::page::Pages;

const SCRIPT: &str = include_str!("search.js");

/// The file of the search.
#[must_use]
pub fn script(package: &Package, pages: &Pages) -> String {
    let mut entries = Vec::new();
    for module in &package.modules {
        let file = pages.file(&module.name);
        entries.push(entry([&module.name, "module", file, &module.text]));
        for item in module.items.iter().filter(|item| item.from.is_none()) {
            add(file, item, &mut entries);
        }
    }
    let index = to_string(&Value::Array(entries)).unwrap_or_default();
    format!("const index = {index};\n{SCRIPT}")
}

fn add(file: &str, item: &Item, entries: &mut Vec<Value>) {
    let place = format!("{file}#{}", item.name);
    entries.push(entry([&item.name, item.kind().unwrap_or_default(), &place, &item.comment.summary()]));
    for member in &item.members {
        add(file, member, entries);
    }
}

fn entry(fields: [&str; 4]) -> Value {
    Value::Array(fields.map(Value::from).to_vec())
}
