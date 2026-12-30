//! The documentation for coding agents (062 FR-007): `llms.txt`, the index of <https://llmstxt.org>, and
//! `llms-full.txt`, with every symbol.

use crate::comment::Comment;
use crate::examples::extension;
use crate::package::{Item, ModuleDoc, Package};
use crate::shown::Shown;
use std::fmt::Write as _;

/// The name of the file with every symbol.
pub const FULL: &str = "llms-full.txt";
/// The name of the index.
pub const INDEX: &str = "llms.txt";

/// The index: one line for each module.
#[must_use]
pub fn index(package: &Package) -> String {
    let mut out = opening(package);
    out.push_str("## Modules\n\n");
    for module in &package.modules {
        let anchor = rtc_content::slug(&module.name);
        let _ = writeln!(out, "- [{}]({FULL}#{anchor}): {}", module.name, about(module));
    }
    out
}

/// Every symbol, with its signature, its first paragraph and one example, or the symbol whose example shows it.
#[must_use]
pub fn full(package: &Package) -> String {
    let mut out = opening(package);
    let shown = Shown::of(package);
    for module in &package.modules {
        let _ = writeln!(out, "## {}\n", module.name);
        if !module.text.is_empty() {
            let _ = writeln!(out, "{}\n", module.text);
        }
        for item in &module.items {
            symbol(module, item, &shown, &mut out);
        }
    }
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

fn opening(package: &Package) -> String {
    let title = if package.name.is_empty() { "Documentation" } else { &package.name };
    let said = if package.description.is_empty() { String::new() } else { format!("> {}\n\n", package.description) };
    format!("# {title}\n\n{said}")
}

/// What a module is, in one line: its own words, or the names that it exports.
fn about(module: &ModuleDoc) -> String {
    let said = Comment::of(&module.text).summary();
    if !said.is_empty() {
        return said;
    }
    let names: Vec<String> = module.items.iter().map(|item| format!("`{}`", item.name)).collect();
    names.join(", ")
}

/// Writes the example of a symbol, or where there is one that shows it.
fn example<'p>(module: &ModuleDoc, item: &'p Item, shown: &Shown<'p>, out: &mut String) {
    if let Some(code) = item.comment.examples.first() {
        let _ = writeln!(out, "```{}\n{code}\n```\n", extension(code));
    } else if let Some((of, user)) = shown.example_of(module, item) {
        let place = if of.name == module.name { String::new() } else { format!(" of `{}`", of.name) };
        let _ = writeln!(out, "The example of `{}`{place} shows it.\n", user.name);
    }
}

fn symbol<'p>(module: &ModuleDoc, item: &'p Item, shown: &Shown<'p>, out: &mut String) {
    let _ = writeln!(out, "### {}\n\n```ts\n{}\n```\n", item.name, item.signature);
    if let Some(from) = &item.from {
        let _ = writeln!(out, "See `{from}`.\n");
        return;
    }
    if let Some(why) = &item.comment.deprecated {
        let _ = writeln!(out, "Deprecated: {why}\n");
    }
    let paragraph = item.comment.text.split("\n\n").next().unwrap_or_default();
    if !paragraph.is_empty() {
        let _ = writeln!(out, "{paragraph}\n");
    }
    example(module, item, shown, out);
    for member in &item.members {
        let said = member.comment.summary();
        let said = if said.is_empty() { said } else { format!(": {said}") };
        // The signature of a member may have more than one line, and what is between accents has one.
        let signature = member.signature.split_whitespace().collect::<Vec<_>>().join(" ");
        let _ = writeln!(out, "- `{signature}`{said}");
    }
    if !item.members.is_empty() {
        out.push('\n');
    }
}
