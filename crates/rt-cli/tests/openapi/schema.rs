//! Validation against the official schema of `OpenAPI` 3.1 documents, with the keywords of JSON Schema 2020-12 that it uses.

use std::collections::BTreeSet;

use rt_json_core::{Object, Value, parse};

/// `https://spec.openapis.org/oas/3.1/schema/2025-09-15`.
const SCHEMA: &str = include_str!("data/oas-3.1.schema.json");
/// Where the only `$dynamicAnchor` of the schema is: a Schema Object, whose content this schema does not check.
const DYNAMIC: (&str, &str) = ("#meta", "#/$defs/schema");
/// Keywords that only describe, and `format`, which 2020-12 lets a validator skip.
const ANNOTATIONS: [&str; 9] =
    ["$comment", "$id", "$schema", "$dynamicAnchor", "$defs", "default", "description", "format", "title"];
/// The keywords whose rules are looked at together with those of the same object.
const TOGETHER: [&str; 6] =
    ["properties", "patternProperties", "additionalProperties", "unevaluatedProperties", "then", "else"];

/// What is wrong in a document, one line each.
pub fn errors(document: &Value) -> Vec<String> {
    let root = parse(SCHEMA.as_bytes()).expect("the schema is JSON");
    let mut found = Vec::new();
    Checker { root: &root }.check(&root, document, "$", &mut found);
    found
}

/// The members of an object that a rule has looked at.
type Seen = BTreeSet<String>;

struct Checker<'s> {
    root: &'s Value,
}

impl Checker<'_> {
    fn resolve(&self, reference: &str) -> &Value {
        let reference = if reference == DYNAMIC.0 { DYNAMIC.1 } else { reference };
        let steps = reference.trim_start_matches('#').split('/').filter(|step| !step.is_empty());
        steps.fold(self.root, |at, step| at.get(step).expect("the place of the reference"))
    }

    /// What `value` has looked at when it is right; none when it is not.
    fn seen(&self, schema: &Value, value: &Value) -> Option<Seen> {
        let mut found = Vec::new();
        let seen = self.check(schema, value, "$", &mut found);
        found.is_empty().then_some(seen)
    }

    /// What `value` has looked at of each schema of a list for which it is right.
    fn right(&self, schemas: &Value, value: &Value) -> Vec<Seen> {
        let schemas = schemas.as_array().expect("a list").iter();
        schemas.filter_map(|schema| self.seen(schema, value)).collect()
    }

    /// The `then` of a schema for a value that its `if` takes, and its `else` for another.
    fn branch(&self, (schema, condition): (&Value, &Value), value: &Value, at: &str, found: &mut Vec<String>) -> Seen {
        let holds = self.seen(condition, value);
        let next = schema.get(if holds.is_some() { "then" } else { "else" });
        let seen = next.map(|next| self.check(next, value, at, found));
        holds.into_iter().chain(seen).flatten().collect()
    }

    fn check(&self, schema: &Value, value: &Value, at: &str, found: &mut Vec<String>) -> Seen {
        let rules = match schema {
            Value::Bool(true) => return Seen::new(),
            Value::Bool(false) => {
                found.push(format!("{at}: nothing goes here"));
                return Seen::new();
            }
            other => other.as_object().expect("a schema is an object or a boolean"),
        };
        let mut seen = Seen::new();
        for (keyword, rule) in rules.iter() {
            let is_right = match keyword {
                "$ref" | "$dynamicRef" => {
                    let schema = self.resolve(rule.as_str().expect("a reference"));
                    seen.extend(self.check(schema, value, at, found));
                    true
                }
                "allOf" => {
                    for schema in rule.as_array().expect("a list") {
                        seen.extend(self.check(schema, value, at, found));
                    }
                    true
                }
                "anyOf" | "oneOf" => {
                    let right = self.right(rule, value);
                    let count = right.len();
                    seen.extend(right.into_iter().flatten());
                    if keyword == "oneOf" { count == 1 } else { count > 0 }
                }
                "if" => {
                    seen.extend(self.branch((schema, rule), value, at, found));
                    true
                }
                "dependentSchemas" => {
                    let is_there = |key: &str| value.get(key).is_some();
                    for (_, schema) in rule.as_object().expect("an object").iter().filter(|(key, _)| is_there(key)) {
                        seen.extend(self.check(schema, value, at, found));
                    }
                    true
                }
                _ if TOGETHER.contains(&keyword) || ANNOTATIONS.contains(&keyword) => true,
                _ => self.holds(keyword, rule, value),
            };
            if !is_right {
                found.push(format!("{at}: `{keyword}` fails"));
            }
        }
        self.members(schema, value, at, (&mut seen, found));
        seen
    }

    fn holds(&self, keyword: &str, rule: &Value, value: &Value) -> bool {
        let size = |rule: &Value| usize::try_from(rule.as_u64().expect("a size")).expect("a small size");
        match keyword {
            "type" => match rule {
                Value::Array(names) => names.iter().any(|name| has_type(value, name.as_str().expect("a type"))),
                name => has_type(value, name.as_str().expect("a type")),
            },
            "enum" => rule.as_array().expect("a list").contains(value),
            "const" => rule == value,
            "not" => self.seen(rule, value).is_none(),
            "required" => value.as_object().is_none_or(|object| {
                let mut names = rule.as_array().expect("a list").iter();
                names.all(|name| object.get(name.as_str().expect("a name")).is_some())
            }),
            "items" => value.as_array().is_none_or(|items| items.iter().all(|item| self.seen(rule, item).is_some())),
            "propertyNames" => value
                .as_object()
                .is_none_or(|object| object.iter().all(|(name, _)| self.seen(rule, &Value::from(name)).is_some())),
            "minItems" => value.as_array().is_none_or(|items| items.len() >= size(rule)),
            "minProperties" => value.as_object().is_none_or(|object| object.len() >= size(rule)),
            "maxProperties" => value.as_object().is_none_or(|object| object.len() <= size(rule)),
            "uniqueItems" => {
                value.as_array().is_none_or(|items| (0..items.len()).all(|at| !items[..at].contains(&items[at])))
            }
            "pattern" => value.as_str().is_none_or(|text| matches(rule.as_str().expect("a pattern"), text)),
            _ => panic!("the validator does not know `{keyword}`"),
        }
    }

    /// The members of an object. `unevaluatedProperties` is for those that no other rule has looked at.
    fn members(&self, schema: &Value, value: &Value, at: &str, (seen, found): (&mut Seen, &mut Vec<String>)) {
        let Some(object) = value.as_object() else { return };
        for (name, member) in object.iter() {
            let at = format!("{at}.{name}");
            let own = schema.get("properties").and_then(|properties| properties.get(name));
            let patterns = schema.get("patternProperties").and_then(Value::as_object);
            let by_pattern =
                patterns.into_iter().flat_map(Object::iter).filter(|(pattern, _)| matches(pattern, name));
            let mut rules: Vec<&Value> = own.into_iter().chain(by_pattern.map(|(_, schema)| schema)).collect();
            if rules.is_empty() {
                rules.extend(schema.get("additionalProperties"));
            }
            if rules.is_empty() && !seen.contains(name) {
                rules.extend(schema.get("unevaluatedProperties"));
            }
            for rule in rules {
                self.check(rule, member, &at, found);
                seen.insert(name.to_owned());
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
        "null" => value.is_null(),
        _ => panic!("the validator does not know the type `{name}`"),
    }
}

/// The patterns of the schema, in the dialect of `rt-regex`.
fn matches(pattern: &str, text: &str) -> bool {
    rt_regex::Regex::new(pattern).expect("a pattern of the schema").find(text).is_some()
}
