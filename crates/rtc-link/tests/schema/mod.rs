//! Validation against the official schema of `CycloneDX` 1.6, with the keywords of JSON Schema (draft 7) that it uses.

use rt_json_core::{Value, parse};

const BOM: &str = include_str!("../data/bom-1.6.schema.json");
const SPDX: &str = include_str!("../data/spdx.schema.json");
const JSF: &str = include_str!("../data/jsf-0.82.schema.json");

/// Keywords that only describe, and `format`, which draft 7 lets a validator skip.
const ANNOTATIONS: [&str; 13] = [
    "$comment",
    "$id",
    "$schema",
    "default",
    "definitions",
    "deprecated",
    "description",
    "examples",
    "format",
    "meta:enum",
    "title",
    "readOnly",
    "contentEncoding",
];

/// What is wrong in a bill of materials, one line each.
pub fn errors(bill: &Value) -> Vec<String> {
    let schemas = [("", BOM), ("spdx.schema.json", SPDX), ("jsf-0.82.schema.json", JSF)]
        .map(|(name, text)| (name, parse(text.as_bytes()).expect("the schema is JSON")));
    let mut found = Vec::new();
    Checker { schemas: &schemas }.check("", &schemas[0].1, bill, "$", &mut found);
    found
}

struct Checker<'s> {
    schemas: &'s [(&'static str, Value)],
}

impl Checker<'_> {
    /// The schema of a reference, with the name of its file.
    fn resolve<'r>(&'r self, file: &'r str, reference: &'r str) -> (&'r str, &'r Value) {
        let (name, path) = reference.split_once('#').unwrap_or((reference, ""));
        let name = if name.is_empty() { file } else { name };
        let (_, root) = self.schemas.iter().find(|(other, _)| *other == name).expect("the file of the reference");
        let steps = path.split('/').filter(|step| !step.is_empty());
        (name, steps.fold(root, |at, step| at.get(step).expect("the place of the reference")))
    }

    fn valid(&self, file: &str, schema: &Value, value: &Value) -> bool {
        let mut found = Vec::new();
        self.check(file, schema, value, "$", &mut found);
        found.is_empty()
    }

    fn check(&self, file: &str, schema: &Value, value: &Value, at: &str, found: &mut Vec<String>) {
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            let (file, schema) = self.resolve(file, reference);
            self.check(file, schema, value, at, found);
            return;
        }
        for (keyword, rule) in schema.as_object().expect("a schema is an object").iter() {
            let correct = match keyword {
                "properties" | "additionalProperties" | "items" | "additionalItems" => continue,
                "type" => has_type(value, rule.as_str().expect("one type")),
                "enum" => rule.as_array().expect("a list").contains(value),
                "const" => rule == value,
                "required" => value.as_object().is_none_or(|object| {
                    rule.as_array()
                        .expect("a list")
                        .iter()
                        .all(|key| object.get(key.as_str().expect("a key")).is_some())
                }),
                "oneOf" | "anyOf" | "allOf" => self.combined(file, keyword, rule, value),
                "minItems" => value.as_array().is_none_or(|items| items.len() as u64 >= rule.as_u64().expect("a size")),
                "maxItems" => value.as_array().is_none_or(|items| items.len() as u64 <= rule.as_u64().expect("a size")),
                "uniqueItems" => value
                    .as_array()
                    .is_none_or(|items| items.iter().enumerate().all(|(index, item)| !items[..index].contains(item))),
                "minLength" => {
                    value.as_str().is_none_or(|text| text.chars().count() as u64 >= rule.as_u64().expect("a size"))
                }
                "maxLength" => {
                    value.as_str().is_none_or(|text| text.chars().count() as u64 <= rule.as_u64().expect("a size"))
                }
                "minimum" => value.as_i64().is_none_or(|number| number >= rule.as_i64().expect("a bound")),
                "maximum" => value.as_i64().is_none_or(|number| number <= rule.as_i64().expect("a bound")),
                "pattern" => value.as_str().is_none_or(|text| matches(rule.as_str().expect("a pattern"), text)),
                _ if ANNOTATIONS.contains(&keyword) => true,
                _ => panic!("the validator does not know `{keyword}`"),
            };
            if !correct {
                found.push(format!("{at}: `{keyword}` fails"));
            }
        }
        self.members(file, schema, value, at, found);
    }

    fn combined(&self, file: &str, keyword: &str, rule: &Value, value: &Value) -> bool {
        let schemas = rule.as_array().expect("a list of schemas");
        let count = schemas.iter().filter(|schema| self.valid(file, schema, value)).count();
        match keyword {
            "oneOf" => count == 1,
            "anyOf" => count > 0,
            _ => count == schemas.len(),
        }
    }

    /// The members of an object and the items of an array.
    fn members(&self, file: &str, schema: &Value, value: &Value, at: &str, found: &mut Vec<String>) {
        if let Some(object) = value.as_object() {
            for (key, member) in object.iter() {
                let at = format!("{at}.{key}");
                match schema.get("properties").and_then(|properties| properties.get(key)) {
                    Some(schema) => self.check(file, schema, member, &at, found),
                    None if schema.get("additionalProperties") == Some(&Value::Bool(false)) => {
                        found.push(format!("{at}: the schema has no such member"));
                    }
                    None => {}
                }
            }
        }
        let (Some(items), Some(rule)) = (value.as_array(), schema.get("items")) else { return };
        for (index, item) in items.iter().enumerate() {
            let schema = match rule {
                Value::Array(schemas) => schemas.get(index),
                one => Some(one),
            };
            if let Some(schema) = schema {
                self.check(file, schema, item, &format!("{at}[{index}]"), found);
            }
        }
    }
}

fn has_type(value: &Value, name: &str) -> bool {
    match name {
        "object" => value.as_object().is_some(),
        "array" => value.as_array().is_some(),
        "string" => value.as_str().is_some(),
        "integer" => value.as_i64().is_some(),
        "number" => value.as_f64().is_some(),
        "boolean" => value.as_bool().is_some(),
        _ => panic!("the validator does not know the type `{name}`"),
    }
}

/// The patterns of the members that rt writes: the serial number and a hash.
fn matches(pattern: &str, text: &str) -> bool {
    if pattern.starts_with("^urn:uuid:") {
        let Some(id) = text.strip_prefix("urn:uuid:") else { return false };
        let sizes: Vec<usize> = id.split('-').map(str::len).collect();
        return sizes == [8, 4, 4, 4, 12] && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f' | '-'));
    }
    if pattern.starts_with("^([a-fA-F0-9]{32}|") {
        return [32, 40, 64, 96, 128].contains(&text.len()) && text.chars().all(|c| c.is_ascii_hexdigit());
    }
    if pattern.starts_with("^urn:cdx:") {
        return text.starts_with("urn:cdx:");
    }
    panic!("the validator does not know the pattern `{pattern}`")
}
