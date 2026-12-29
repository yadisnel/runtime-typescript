//! The documentation as JSON (062 FR-001), for the registry and for other tools.

use rt_json_core::{Object, Value, to_string};

use crate::package::{Item, ModuleDoc, Package};

/// The documentation of a project as one JSON value.
#[must_use]
pub fn json(package: &Package) -> String {
    let modules = package.modules.iter().map(module).collect();
    let whole = object([
        ("name", text(&package.name)),
        ("version", text(&package.version)),
        ("description", text(&package.description)),
        ("modules", Value::Array(modules)),
    ]);
    to_string(&whole).unwrap_or_default()
}

fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    let mut object = Object::new();
    for (name, value) in fields {
        object.insert(name, value);
    }
    Value::Object(object)
}

fn text(text: &str) -> Value {
    Value::from(text)
}

fn optional(said: Option<&String>) -> Value {
    said.map_or(Value::Null, |said| text(said))
}

fn module(module: &ModuleDoc) -> Value {
    object([
        ("name", text(&module.name)),
        ("path", text(&module.path)),
        ("text", text(&module.text)),
        ("items", Value::Array(module.items.iter().map(item).collect())),
    ])
}

fn item(item: &Item) -> Value {
    let comment = &item.comment;
    let params = comment.params.iter().map(|(name, said)| object([("name", text(name)), ("text", text(said))]));
    let throws = comment.throws.iter();
    let throws = throws.map(|(class, said)| object([("type", optional(class.as_ref())), ("text", text(said))]));
    let tags = comment.others.iter().map(|(tag, said)| object([("name", text(tag)), ("text", text(said))]));
    object([
        ("name", text(&item.name)),
        ("kind", item.kind().map_or(Value::Null, text)),
        ("signature", text(&item.signature)),
        ("text", text(&comment.text)),
        ("params", Value::Array(params.collect())),
        ("returns", optional(comment.returns.as_ref())),
        ("throws", Value::Array(throws.collect())),
        ("examples", Value::Array(comment.examples.iter().map(|code| text(code)).collect())),
        ("deprecated", optional(comment.deprecated.as_ref())),
        ("tags", Value::Array(tags.collect())),
        ("from", optional(item.from.as_ref())),
        ("members", Value::Array(item.members.iter().map(self::item).collect())),
    ])
}
