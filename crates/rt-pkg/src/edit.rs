//! Changes of `rt.toml` that leave the rest of its text as it was: a dependency that comes or goes, and a key of a
//! table.

use std::ops::Range;

use rt_toml::tree::{self, Key, Table, Value};

use crate::lock::quoted;

/// A key as `rt.toml` writes it: in quotes when it is not a plain word.
#[must_use]
pub fn key(name: &str) -> String {
    let is_plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    if is_plain { name.to_owned() } else { quoted(name) }
}

/// The table of a path of names.
fn table<'t>(root: &'t Table, path: &[&str]) -> Option<&'t Table> {
    path.iter().try_fold(root, |table, name| match &table.get(name)?.value {
        Value::Table(table) => Some(table),
        _ => None,
    })
}

/// Where the line of a byte ends, after its line feed.
fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |end| at + end + 1)
}

/// Where the line of a byte starts.
fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |end| end + 1)
}

/// The keys of a table with the bytes of their values.
fn entries(table: &Table) -> impl Iterator<Item = (&Key, Range<usize>)> {
    table.iter().map(|(key, item)| (key, item.span.clone()))
}

/// The text with something in the place of some bytes.
fn with(text: &str, at: Range<usize>, new: &str) -> String {
    format!("{}{new}{}", &text[..at.start], &text[at.end..])
}

/// Whether the entry is one line `key = value` of a table with a header, and not a table of its own.
fn is_line(text: &str, key: &Key, value: &Range<usize>) -> bool {
    text.get(key.span.end..value.start).is_some_and(|between| between.trim() == "=")
        && text[line_start(text, key.span.start)..key.span.start].trim().is_empty()
}

/// Where the line after the header `[name]` of a table starts.
fn after_header(text: &str, name: &str) -> Option<usize> {
    let written = format!("[{name}]");
    let mut lines = text.lines().scan(0, |at, one| {
        *at = line_end(text, *at);
        Some((one, *at))
    });
    lines.find(|(one, _)| one.split('#').next().unwrap_or_default().trim() == written).map(|(_, at)| at)
}

/// The text with a table of one line at its end.
fn at_end(text: &str, header: &str, line: &str) -> String {
    let gap = if text.is_empty() || text.ends_with("\n\n") { "" } else { "\n" };
    let end = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    format!("{text}{end}{gap}[{header}]\n{line}\n")
}

/// Sets a key of a table, which is made at the end when it is not there.
///
/// # Errors
///
/// When the text has a form that this does not change, to say what to write by hand.
pub fn set(text: &str, path: &[&str], name: &str, value: &str) -> Result<String, String> {
    let line = format!("{} = {value}", key(name));
    let header = path.iter().map(|part| key(part)).collect::<Vec<_>>().join(".");
    let by_hand = || format!("cannot change this form of `[{header}]`; write there `{line}`");
    let root = tree::parse(text).map_err(|_| by_hand())?;
    let new = match table(&root, path) {
        Some(table) if table.get(name).is_some() => {
            let found = entries(table).find(|(key, _)| key.name == name);
            let (key, span) = found.filter(|(key, span)| is_line(text, key, span)).ok_or_else(by_hand)?;
            with(text, span.start.max(key.span.end)..span.end, value)
        }
        Some(table) => {
            let lines = entries(table).filter(|(key, span)| is_line(text, key, span));
            let last = lines.map(|(_, span)| line_end(text, span.end)).max();
            // One that only has tables, as `[dependencies.policy]`, may have no header of its own.
            match last.or_else(|| after_header(text, &header)) {
                Some(at) => insert(text, at, &line),
                None => at_end(text, &header, &line),
            }
        }
        None => at_end(text, &header, &line),
    };
    // What the text says is what was asked for, whatever its form.
    let right = tree::parse(&new).is_ok_and(|root| table(&root, path).is_some_and(|table| table.get(name).is_some()));
    if right { Ok(new) } else { Err(by_hand()) }
}

/// The text with a line at a place where one starts.
fn insert(text: &str, at: usize, line: &str) -> String {
    let before = if text[..at].ends_with('\n') || at == 0 { "" } else { "\n" };
    with(text, at..at, &format!("{before}{line}\n"))
}

/// Removes a key of a table; the text as it was when the table does not have it.
///
/// # Errors
///
/// When the text has a form that this does not change.
pub fn unset(text: &str, path: &[&str], name: &str) -> Result<String, String> {
    let by_hand = || format!("cannot remove `{name}`, which `rt.toml` writes in a form that rt does not change");
    let root = tree::parse(text).map_err(|_| by_hand())?;
    let Some(found) = table(&root, path).and_then(|table| entries(table).find(|(key, _)| key.name == name)) else {
        return Ok(text.to_owned());
    };
    let (key, span) = found;
    if !is_line(text, key, &span) {
        return Err(by_hand());
    }
    Ok(with(text, line_start(text, key.span.start)..line_end(text, span.end), ""))
}
