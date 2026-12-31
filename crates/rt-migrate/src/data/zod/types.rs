//! The text of the type that a schema becomes.

use std::collections::HashMap;

use super::schema::{Base, Field, Schema};
use crate::data::facts::Key;

/// The types of `rt:validate` that are a text already.
const TEXTS: [&str; 3] = ["Email", "Iso8601", "Uuid"];

/// The names that the schemas of a project have as types.
pub type Names = HashMap<Key, String>;

/// Whether a type is of the input, where a field with a default may not be there, or of what the program gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Input,
    Output,
}

/// The type of the input of the one called `name`, and the function that gives its defaults to one.
pub fn input_name(name: &str) -> String {
    format!("{name}Input")
}

pub fn completed_name(name: &str) -> String {
    format!("completed{name}")
}

/// The type of a schema, without the word that says that it may be missing.
pub fn written(schema: &Schema, names: &Names) -> String {
    let mut parts: Vec<String> = match &schema.base {
        Base::Word(word) => vec![(*word).to_owned()],
        Base::Text if schema.checks.iter().any(|own| TEXTS.contains(&own.as_str())) => Vec::new(),
        Base::Text => vec!["string".to_owned()],
        Base::Number { is_integer: false, .. } => vec!["number".to_owned()],
        Base::Number { .. } => vec!["number".to_owned(), "Integer".to_owned()],
        Base::Literals(values) => vec![values.join(" | ")],
        Base::List(own) => {
            let own = written(own, names);
            vec![if own.contains([' ', '{']) { format!("({own})[]") } else { format!("{own}[]") }]
        }
        Base::Tuple(all) => vec![format!("[{}]", joined(all, names, ", "))],
        Base::Union(all) => vec![joined(all, names, " | ")],
        Base::Object(fields) => vec![format!("{{\n{}}}", members(fields, names, Side::Output))],
        Base::Named(key) => vec![names.get(key).cloned().unwrap_or_else(|| key.name.clone())],
    };
    parts.extend(schema.checks.iter().cloned());
    let own = parts.join(" & ");
    if schema.is_nullable { format!("{own} | null") } else { own }
}

fn joined(all: &[Schema], names: &Names, between: &str) -> String {
    all.iter().map(|own| written(own, names)).collect::<Vec<_>>().join(between)
}

/// The fields of an object, each one in its line.
fn members(fields: &[Field], names: &Names, side: Side) -> String {
    let line = |field: &Field| {
        let Field { name, comments, schema } = field;
        let is_missing = schema.is_optional || side == Side::Input && schema.default.is_some();
        // The program may give it `undefined`, as in the types of Zod.
        let (mark, more) = if is_missing { ("?", " | undefined") } else { ("", "") };
        format!("{comments}{name}{mark}: {}{more};\n", written(schema, names))
    };
    fields.iter().map(line).collect()
}

/// The declarations of the type `name` of a schema.
pub fn declared(schema: &Schema, name: &str, names: &Names, is_exported: bool) -> String {
    let export = if is_exported { "export " } else { "" };
    let Schema { base: Base::Object(fields), is_nullable: false, .. } = schema else {
        return format!("{export}type {name} = {};", written(schema, names));
    };
    let interface = |name: &str, side| format!("{export}interface {name} {{\n{}}}", members(fields, names, side));
    let own = interface(name, Side::Output);
    let defaults: Vec<String> = schema.defaults().map(completed).collect();
    if defaults.is_empty() {
        return own;
    }
    let (input, function) = (input_name(name), completed_name(name));
    format!(
        "{own}\n\n{}\n\n{export}function {function}(given: {input}): {name} {{\n  return {{ ...given, {} }};\n}}",
        interface(&input, Side::Input),
        defaults.join(", ")
    )
}

/// The property that gives a field its default.
fn completed(field: &Field) -> String {
    let Field { name, schema, .. } = field;
    let default = schema.default.as_deref().unwrap_or("undefined");
    let own = if name.starts_with(['"', '\'']) { format!("given[{name}]") } else { format!("given.{name}") };
    if schema.is_nullable {
        format!("{name}: {own} === undefined ? {default} : {own}")
    } else {
        format!("{name}: {own} ?? {default}")
    }
}

/// The names of `rt:validate` in a text.
pub fn of_module(text: &str) -> impl Iterator<Item = &str> {
    const NAMES: [&str; 14] = [
        "Email",
        "Integer",
        "Iso8601",
        "Max",
        "MaxLength",
        "Min",
        "MinLength",
        "Pattern",
        "Trim",
        "Uuid",
        "ValidationError",
        "is",
        "tryValidate",
        "validate",
    ];
    crate::source::names(text).filter(|name| NAMES.contains(name))
}
