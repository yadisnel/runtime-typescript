//! JSON modules (006 FR-002): a `.json` file imported with `with { type: "json" }` is the module
//! `export default <value>;`, its value written back as TypeScript, so its type is inferred from the content as
//! TypeScript infers the type of a JSON module. The file must be JSON (RFC 8259), read by `rt-json-core`; a repeated
//! key is an error, as it is in an object literal of strict TypeScript.

use std::fmt::Write as _;

use rt_json_core::{Number, Value};

use crate::codes;
use crate::parse::{Diagnostic, FileKind, Parsed, parse_file};

/// The module of a JSON file, or its one diagnostic.
#[must_use]
pub fn parse_json_module(bytes: &[u8]) -> Parsed {
    match json_module_source(bytes) {
        Ok(source) => parse_file(source.as_bytes(), FileKind::Ts),
        Err(diagnostic) => Parsed { program: None, comments: Vec::new(), diagnostics: vec![diagnostic] },
    }
}

/// The TypeScript text of the module of a JSON file.
///
/// # Errors
///
/// The text is not JSON: the diagnostic `syntax::invalid-json` at the byte where reading failed.
pub fn json_module_source(bytes: &[u8]) -> Result<String, Diagnostic> {
    let value = rt_json_core::parse(bytes).map_err(|error| {
        let start = u32::try_from(error.offset).unwrap_or(u32::MAX);
        Diagnostic {
            code: codes::INVALID_JSON,
            message: format!("this file is not valid JSON: {error}"),
            start,
            end: start.saturating_add(1),
        }
    })?;
    let mut out = String::from("export default ");
    write(&value, &mut out);
    out.push_str(";\n");
    Ok(out)
}

/// Writes a value as a TypeScript expression that evaluates to what `JSON.parse` gives.
fn write(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(Number::Int(n)) => out.push_str(&n.to_string()),
        Value::Number(Number::UInt(n)) => out.push_str(&n.to_string()),
        // The shortest digits that read back to the same double, with an exponent so that no value is long.
        Value::Number(Number::Float(f)) => {
            // Writing to a `String` cannot fail.
            let _ = write!(out, "{f:e}");
        }
        Value::Number(Number::Big(digits)) => out.push_str(digits),
        Value::String(s) => rt_json_core::go::write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(object) => {
            out.push('{');
            for (i, (key, item)) in object.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                // In an object literal `__proto__: v` sets the prototype; `JSON.parse` makes an own property.
                if key == "__proto__" {
                    out.push_str("[\"__proto__\"]");
                } else {
                    rt_json_core::go::write_string(key, out);
                }
                out.push(':');
                write(item, out);
            }
            out.push('}');
        }
    }
}
