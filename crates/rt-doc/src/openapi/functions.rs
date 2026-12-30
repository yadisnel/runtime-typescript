//! The server functions of a project in its `OpenAPI` document (044 `contracts/wire.md`).

use rt_json_core::{Object, Value};
use rtc_analysis::validated::Kind;
use rtc_types::ir::{FunctionKind, ServerFunction};

use super::parts::{content, list, object, reference, text};
use super::{BAD_REQUEST, JSON, PROBLEM, PROBLEM_JSON, UNSUPPORTED, Writer, place_of, put, request_body};
use crate::comment::Comment;

/// What the URL of a function has before its name.
const FOLDER: &str = "/_rt/fn/";
/// The parameter with the input of a function that a `GET` calls.
const INPUT: &str = "i";
/// The header with the token that keeps other sites from calling an action.
const TOKEN: &str = "x-rt-csrf";
const EVENTS: &str = "text/event-stream";
const FORBIDDEN: u16 = 403;

impl Writer<'_> {
    /// Adds the server functions to the paths.
    pub(super) fn functions(&mut self, paths: &mut Object) {
        let program = &self.operations.analysis.checked.program;
        let all: &[ServerFunction] = program.functions.as_ref().map_or(&[], |functions| &functions.all);
        for function in all {
            let path = format!("{FOLDER}{}", function.name);
            let is_read = matches!(function.kind, FunctionKind::Query | FunctionKind::Stream);
            let written = self.function(function, is_read);
            put(paths, &path, if is_read { "get" } else { "post" }, written);
        }
    }

    fn function(&mut self, function: &ServerFunction, is_read: bool) -> Value {
        let module = self.operations.analysis.typed[function.file];
        let comment = self.comment(module, place_of(self.operations, module, &function.export));
        let place = function.export.clone();
        let mut out = self.described(function.export.clone(), &comment);
        let input = self.kind(function.input);
        let has_input = !matches!(input, None | Some(Kind::Undefined));
        let example = comment.body_example.as_deref();
        if is_read && has_input {
            let schema = self.schema(function.input, &place);
            let contents = object([(JSON, content(schema, example))]);
            let is_required = !self.may_lack(function.input);
            out.insert(
                "parameters",
                list([object([
                    ("name", text(INPUT)),
                    ("in", text("query")),
                    ("required", Value::Bool(is_required)),
                    ("content", contents),
                ])]),
            );
        }
        if !is_read {
            let token =
                object([("name", text(TOKEN)), ("in", text("header")), ("schema", object([("type", text("string"))]))]);
            out.insert("parameters", list([token]));
            if has_input {
                let schema = self.schema(function.input, &place);
                out.insert("requestBody", request_body(schema, matches!(input, Some(Kind::Object(_))), example));
            }
        }
        out.insert("responses", self.results(function, &comment, is_read));
        Value::Object(out)
    }

    fn results(&mut self, function: &ServerFunction, comment: &Comment, is_read: bool) -> Value {
        let said = comment.returns.as_deref().unwrap_or("The output of the function");
        let mut out = Object::new();
        let is_nothing = matches!(self.kind(function.output), Some(Kind::Undefined));
        if function.kind == FunctionKind::Stream {
            let events = object([(EVENTS, content(object([("type", text("string"))]), None))]);
            out.insert("200", object([("description", text(said)), ("content", events)]));
        } else {
            if !is_nothing || function.kind == FunctionKind::Form {
                let schema = self.schema(function.output, &function.export);
                let schema = if function.kind == FunctionKind::Form { result_of(schema, is_nothing) } else { schema };
                let contents = object([(JSON, content(schema, comment.answer_example.as_deref()))]);
                out.insert("200", object([("description", text(said)), ("content", contents)]));
            }
            if function.kind != FunctionKind::Form && (is_nothing || self.may_lack(function.output)) {
                out.insert("204", object([("description", text("The function gives nothing"))]));
            }
        }
        let refused = [BAD_REQUEST, FORBIDDEN, UNSUPPORTED];
        for status in refused.into_iter().filter(|status| !is_read || *status == BAD_REQUEST) {
            let contents = object([(PROBLEM_JSON, content(reference(PROBLEM), None))]);
            let reason = rt_http_proto::server1::reason_phrase(status);
            out.insert(status.to_string(), object([("description", text(reason)), ("content", contents)]));
        }
        Value::Object(out)
    }
}

/// The result of an action of a form (044 FR-013): its value, or what is wrong with its fields.
fn result_of(value: Value, is_nothing: bool) -> Value {
    let is_ok = |ok: bool| object([("const", Value::Bool(ok))]);
    let string = || object([("type", text("string"))]);
    let texts = object([("type", text("array")), ("items", string())]);
    let pairs = |of: Value| {
        let pair = object([("type", text("array")), ("prefixItems", list([string(), of]))]);
        object([("type", text("array")), ("items", pair)])
    };
    let mut right = Object::new();
    right.insert("ok", is_ok(true));
    if !is_nothing {
        right.insert("value", value);
    }
    let wrong = object([
        ("ok", is_ok(false)),
        ("fieldErrors", pairs(texts)),
        ("formError", string()),
        ("values", pairs(string())),
    ]);
    let one = |properties: Value, required: Value| {
        object([("type", text("object")), ("properties", properties), ("required", required)])
    };
    let right = one(Value::Object(right), list([text("ok")]));
    let wrong = one(wrong, list([text("ok"), text("fieldErrors"), text("values")]));
    object([("anyOf", list([right, wrong]))])
}
