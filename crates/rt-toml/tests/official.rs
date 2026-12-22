//! The official test suite of TOML 1.1 (`toml-lang/toml-test`): each valid document gives the values its JSON file
//! says, and each invalid one an error.

use std::path::{Path, PathBuf};

use rt_json_core as json;
use rt_toml::tree::{Item, Table, Value, parse};

fn documents(folder: &str) -> Vec<PathBuf> {
    fn collect(folder: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).expect("a folder of the suite") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                collect(&path, out);
            } else if path.extension().is_some_and(|e| e == "toml") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    collect(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/toml-test")
            .join(folder),
        &mut out,
    );
    out.sort();
    out
}

/// Whether a table has what the JSON object says.
fn same_table(table: &Table, expected: &json::Object) -> bool {
    table.iter().count() == expected.len()
        && table.iter().all(|(key, item)| {
            expected
                .get(&key.name)
                .is_some_and(|wanted| same(item, wanted))
        })
}

/// Whether a value is the one the JSON says: a scalar is `{"type": …, "value": …}`.
fn same(item: &Item, expected: &json::Value) -> bool {
    match (&item.value, expected) {
        (Value::Table(table), json::Value::Object(wanted)) => same_table(table, wanted),
        (Value::Array(items), json::Value::Array(wanted)) => {
            items.len() == wanted.len()
                && items
                    .iter()
                    .zip(wanted)
                    .all(|(item, wanted)| same(item, wanted))
        }
        (value, json::Value::Object(wanted)) => {
            let field = |name| {
                wanted
                    .get(name)
                    .and_then(json::Value::as_str)
                    .unwrap_or_default()
            };
            same_scalar(value, field("type"), field("value"))
        }
        _ => false,
    }
}

fn same_scalar(value: &Value, kind: &str, text: &str) -> bool {
    match (value, kind) {
        (Value::String(value), "string") => value == text,
        (Value::Integer(value), "integer") => text.parse() == Ok(*value),
        (Value::Boolean(value), "bool") => text.parse() == Ok(*value),
        (Value::Float(value), "float") => {
            let wanted: f64 = text.parse().expect("a float");
            wanted.to_bits() == value.to_bits() || (wanted.is_nan() && value.is_nan())
        }
        (Value::DateTime(value), "datetime" | "datetime-local" | "date-local" | "time-local") => {
            normal(value) == normal(text)
        }
        _ => false,
    }
}

/// A date-time with `T` between its parts, a second and no zeros at the end of its fraction.
fn normal(text: &str) -> String {
    let mut text = text.to_uppercase().replace(' ', "T").replace("+00:00", "Z");
    let clock = text.find(':').map(|at| at - 2);
    if let Some(at) = clock.filter(|at| text.as_bytes().get(at + 5) != Some(&b':')) {
        text.insert_str(at + 5, ":00");
    }
    if let Some(point) = text.find('.') {
        let end = text[point + 1..]
            .find(|c: char| !c.is_ascii_digit())
            .map_or(text.len(), |n| point + 1 + n);
        let digits = text[point..end]
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned();
        text.replace_range(point..end, &digits);
    }
    text
}

#[test]
fn every_valid_document_gives_its_values() {
    let mut failures = Vec::new();
    let documents = documents("valid");
    assert!(documents.len() > 200, "{}", documents.len());
    for path in documents {
        let text = std::fs::read_to_string(&path).expect("a document");
        let wanted = std::fs::read(path.with_extension("json")).expect("its values");
        let wanted = json::parse(&wanted).expect("JSON");
        let wanted = wanted.as_object().expect("an object");
        match parse(&text) {
            Ok(table) if same_table(&table, wanted) => {}
            Ok(table) => failures.push(format!("{}: {table:?}", path.display())),
            Err(errors) => failures.push(format!("{}: {errors:?}", path.display())),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_invalid_document_is_refused() {
    let documents = documents("invalid");
    assert!(documents.len() > 400, "{}", documents.len());
    let accepted: Vec<String> = documents
        .iter()
        // A file that is not UTF-8 is refused before it is read as TOML.
        .filter_map(|path| std::fs::read_to_string(path).ok().map(|text| (path, text)))
        .filter(|(_, text)| parse(text).is_ok())
        .map(|(path, _)| path.display().to_string())
        .collect();
    assert!(accepted.is_empty(), "accepted: {}", accepted.join("\n"));
}
