//! The small values of an `OpenAPI` document.

use rt_json_core::{Object, Value, parse};

use super::SCHEMAS;

pub(super) fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    let mut object = Object::new();
    for (name, value) in fields {
        object.insert(name, value);
    }
    Value::Object(object)
}

pub(super) fn list<const N: usize>(items: [Value; N]) -> Value {
    Value::Array(items.into())
}

pub(super) fn text(text: &str) -> Value {
    Value::from(text)
}

fn typed(name: &str) -> Value {
    object([("type", text(name))])
}

/// The schema of the components with the name `name`.
pub(super) fn reference(name: &str) -> Value {
    object([("$ref", text(&format!("{SCHEMAS}{name}")))])
}

/// What a type of content has: its schema and, when the comment gives one that is JSON, an example.
pub(super) fn content(schema: Value, example: Option<&str>) -> Value {
    let mut out = Object::new();
    out.insert("schema", schema);
    if let Some(example) = example.and_then(|example| parse(example.as_bytes()).ok()) {
        out.insert("example", example);
    }
    Value::Object(out)
}

/// The schema of the document of an error (RFC 9457), with what is wrong in a query or a body and in the input of a server
/// function.
pub(super) fn problem_schema() -> Value {
    let item = object([
        ("type", text("object")),
        ("properties", object([("pointer", typed("string")), ("code", typed("string")), ("detail", typed("string"))])),
        ("required", list([text("pointer"), text("code"), text("detail")])),
    ]);
    let texts = object([("type", text("array")), ("items", typed("string"))]);
    let properties = object([
        ("type", typed("string")),
        ("title", typed("string")),
        ("status", typed("integer")),
        ("detail", typed("string")),
        ("code", typed("string")),
        ("errors", object([("type", text("array")), ("items", item)])),
        ("fields", object([("type", text("object")), ("additionalProperties", texts)])),
    ]);
    object([("type", text("object")), ("properties", properties), ("required", list([text("type"), text("status")]))])
}
