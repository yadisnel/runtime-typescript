//! The settings file of an application, `rt.config.toml` (039 FR-002), as the JSON that `std/config` merges and
//! validates.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use rt_std_json::Writer;
use rt_toml::tree::{Item, Table, Value, parse};

/// The greatest integer that a `number` holds with those under it.
const MAX_SAFE: u64 = (1 << 53) - 1;

/// What a settings file is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settings {
    /// There is no such file.
    Missing,
    /// Its tables, as a JSON object.
    Json(String),
    /// What is wrong with it, a line for each problem.
    Wrong(String),
}

/// The line and the column of the byte `at` of `text`, from 1; the column counts characters.
fn place(text: &str, at: usize) -> (usize, usize) {
    let before = text.get(..at).unwrap_or(text);
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    (before.matches('\n').count() + 1, before[start..].chars().count() + 1)
}

/// Writes tables and values as JSON, and notes those that have no form in it.
struct Converter<'a> {
    text: &'a str,
    out: Writer,
    wrong: Vec<String>,
}

impl Converter<'_> {
    fn refuse(&mut self, item: &Item, problem: &str) {
        let (line, column) = place(self.text, item.span.start);
        self.wrong.push(format!("{line}:{column}: {problem}"));
        self.out.null();
    }

    fn table(&mut self, table: &Table) {
        self.out.object();
        for (key, item) in table.iter() {
            self.out.key(key.name.as_bytes());
            self.value(item);
        }
        self.out.end_object();
    }

    fn value(&mut self, item: &Item) {
        match &item.value {
            Value::String(text) | Value::DateTime(text) => self.out.string(text.as_bytes()),
            Value::Integer(number) if number.unsigned_abs() > MAX_SAFE => {
                self.refuse(item, &format!("the integer {number} has more than 53 bits; write it as a string"));
            }
            Value::Integer(number) => self.out.i64(*number),
            Value::Float(number) if !number.is_finite() => self.refuse(item, "the number is not finite"),
            Value::Float(number) => self.out.f64(*number),
            Value::Boolean(value) => self.out.boolean(*value),
            Value::Array(items) => {
                self.out.array();
                for item in items {
                    self.value(item);
                }
                self.out.end_array();
            }
            Value::Table(table) => self.table(table),
        }
    }
}

/// The JSON of the TOML document `text`.
#[must_use]
pub fn of_text(text: &str) -> Settings {
    let table = match parse(text) {
        Ok(table) => table,
        Err(errors) => {
            let lines = errors.iter().map(|error| {
                let (line, column) = place(text, error.span.start);
                format!("{line}:{column}: {}", error.message)
            });
            return Settings::Wrong(lines.collect::<Vec<_>>().join("\n"));
        }
    };
    let mut converter = Converter { text, out: Writer::new(Vec::new()), wrong: Vec::new() };
    converter.table(&table);
    if !converter.wrong.is_empty() {
        return Settings::Wrong(converter.wrong.join("\n"));
    }
    Settings::Json(String::from_utf8_lossy(&converter.out.finish()).into_owned())
}

/// The settings of the file at `path`.
#[must_use]
pub fn of_file(path: &Path) -> Settings {
    match std::fs::read_to_string(path) {
        Ok(text) => of_text(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => Settings::Missing,
        Err(error) => Settings::Wrong(format!("the file cannot be read: {error}")),
    }
}

/// The files that the cores have read, so that all of them see the same text after each reload.
#[derive(Debug, Default)]
pub struct Snapshots(Mutex<HashMap<String, (i64, Settings)>>);

impl Snapshots {
    /// The settings of the file at `path` after `reloads` reloads. The first core that asks reads the file; the
    /// others get what it read, and so does a core that comes late to a reload that another one has left behind.
    pub fn read(&self, path: &str, reloads: i64) -> Settings {
        let mut files = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, known)) = files.get(path).filter(|(at, _)| *at >= reloads) {
            return known.clone();
        }
        let read = of_file(Path::new(path));
        files.insert(path.to_owned(), (reloads, read.clone()));
        read
    }
}
