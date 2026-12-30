//! The `OpenAPI` 3.1 document of a project (062 FR-005): its routes and its server functions, with the schemas of their
//! types and what their comments say.

mod functions;
mod parts;

use std::collections::BTreeSet;

use rt_http_proto::server1::reason_phrase;
use rt_json_core::{Object, Value, parse, to_string};
use rt_project::operations::{Answer, Content, Operation, Operations, start_of};
use rt_project::project::Project;
use rtc_analysis::json_schema::Schemas;
use rtc_analysis::validated::{Asked, Classes, Kind, asked_with};
use rtc_types::intern::{Interner, Property, TypeId};

use crate::comment::Comment;
use parts::{content, list, object, problem_schema, reference, text};

/// The version of the specification that the document follows.
const VERSION: &str = "3.1.1";
/// Where the schemas of the types that are inside themselves are.
const SCHEMAS: &str = "#/components/schemas/";
const PROBLEM: &str = "Problem";
const JSON: &str = "application/json";
const PROBLEM_JSON: &str = "application/problem+json";
/// The types of a form.
const FORMS: [&str; 2] = ["application/x-www-form-urlencoded", "multipart/form-data"];
const BAD_REQUEST: u16 = 400;
const UNSUPPORTED: u16 = 415;
/// The name of the answers whose status only the running program knows.
const DEFAULT: &str = "default";

/// The document and what it leaves out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// The document, in JSON.
    pub text: String,
    /// What the document cannot say, one line each.
    pub warnings: Vec<String>,
}

/// The document of the operations of a project.
#[must_use]
pub fn openapi(project: &Project, operations: &Operations) -> Document {
    let mut writer = Writer {
        operations,
        types: operations.analysis.checked.program.types.clone(),
        schemas: Schemas::new(SCHEMAS),
        ids: BTreeSet::new(),
        warnings: Vec::new(),
    };
    let mut paths = Object::new();
    // OpenAPI has one operation for a path and a method; the one for any host goes first.
    let (any, of_hosts): (Vec<&Operation>, Vec<&Operation>) =
        operations.all.iter().partition(|operation| operation.host.is_none());
    for operation in any.into_iter().chain(of_hosts) {
        let written = writer.route(operation);
        let method = operation.method.to_lowercase();
        if !put(&mut paths, &path_of(&operation.pattern), &method, written) {
            let host = operation.host.as_deref().unwrap_or_default();
            let place = format!("{} {}", operation.method, operation.pattern);
            writer
                .warnings
                .push(format!("`{place}` of the host `{host}` is not in the document: another route has it"));
        }
    }
    writer.functions(&mut paths);
    Document { text: writer.document(project, paths), warnings: writer.warnings }
}

/// Puts an operation in its path; false when the path has another one for the method.
fn put(paths: &mut Object, path: &str, method: &str, operation: Value) -> bool {
    let mut item = paths.get(path).and_then(Value::as_object).cloned().unwrap_or_default();
    if item.get(method).is_some() {
        return false;
    }
    item.insert(method, operation);
    paths.insert(path, Value::Object(item));
    true
}

/// A pattern as `OpenAPI` writes it: `/users/{id}` for `/users/:id`.
fn path_of(pattern: &str) -> String {
    let segments = pattern.split('/').map(|segment| match segment.strip_prefix([':', '*']) {
        Some(name) => format!("{{{name}}}"),
        None => segment.to_owned(),
    });
    segments.collect::<Vec<_>>().join("/")
}

/// `users` as `Users`, without the signs that are not of a name.
fn capitalized(segment: &str) -> String {
    let words = segment.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
    let word = |word: &str| word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect();
    words.map(word).collect::<Vec<String>>().concat()
}

/// The name of the operation of a method and a pattern: `getUsersById` for `GET /users/:id`.
fn id_of(method: &str, pattern: &str) -> String {
    let segments = pattern.split('/').filter(|segment| !segment.is_empty());
    let parts = segments.map(|segment| match segment.strip_prefix([':', '*']) {
        Some(name) => format!("By{}", capitalized(name)),
        None => capitalized(segment),
    });
    method.to_lowercase() + &parts.collect::<Vec<_>>().concat()
}

struct Writer<'o> {
    operations: &'o Operations,
    types: Interner,
    schemas: Schemas,
    /// The names of the operations, which are all different.
    ids: BTreeSet<String>,
    warnings: Vec<String>,
}

impl Writer<'_> {
    fn document(&self, project: &Project, paths: Object) -> String {
        let of = |key: &str| project.manifest.text(key);
        let mut info = Object::new();
        info.insert("title", text(of("package.name")));
        info.insert("version", text(of("package.version")));
        if !of("package.description").is_empty() {
            info.insert("description", text(of("package.description")));
        }
        let mut schemas = Object::new();
        schemas.insert(PROBLEM, problem_schema());
        for (name, members) in self.schemas.definitions() {
            schemas.insert(name, value_of(members));
        }
        let mut whole = Object::new();
        whole.insert("openapi", text(VERSION));
        whole.insert("info", Value::Object(info));
        if project.manifest.get("routing.base_path").is_some() {
            whole.insert("servers", list([object([("url", text(of("routing.base_path")))])]));
        }
        whole.insert("paths", Value::Object(paths));
        whole.insert("components", object([("schemas", Value::Object(schemas))]));
        to_string(&Value::Object(whole)).unwrap_or_default()
    }

    /// What the comment of an export of a module of the graph says.
    fn comment(&self, module: usize, start: u32) -> Comment {
        let (source, _) = self.operations.module(module);
        Comment::of(&rtc_syntax::docs::documentation(source, start).unwrap_or_default())
    }

    /// An operation with its name and what its comment says.
    fn described(&mut self, id: String, comment: &Comment) -> Object {
        let mut out = Object::new();
        let names = (2..).map(|number| format!("{id}{number}"));
        let own = std::iter::once(id.clone()).chain(names).find(|name| !self.ids.contains(name)).unwrap_or(id);
        out.insert("operationId", text(&own));
        self.ids.insert(own);
        let summary = comment.summary();
        if !summary.is_empty() {
            out.insert("summary", text(&summary));
        }
        if comment.text.split_whitespace().ne(summary.split_whitespace()) {
            out.insert("description", text(&comment.text));
        }
        if comment.deprecated.is_some() {
            out.insert("deprecated", Value::Bool(true));
        }
        out
    }

    fn route(&mut self, operation: &Operation) -> Value {
        let comment = self.comment(operation.module, operation.start);
        let place = format!("{} {}", operation.method, operation.pattern);
        let mut out = self.described(id_of(operation.method, &operation.pattern), &comment);
        if let Some(host) = &operation.host {
            out.insert("servers", list([object([("url", text(&format!("https://{host}")))])]));
        }
        let mut parameters = self.path_parameters(operation, &comment, &place);
        for query in &operation.queries {
            parameters.extend(self.query_parameters(*query, &comment, &place));
        }
        if !parameters.is_empty() {
            out.insert("parameters", Value::Array(parameters));
        }
        if !operation.bodies.is_empty() {
            let example = comment.body_example.as_deref();
            let bodies = operation.bodies.iter().map(|body| self.schema(*body, &place)).collect();
            let is_object = operation.bodies.iter().all(|body| matches!(self.kind(*body), Some(Kind::Object(_))));
            out.insert("requestBody", request_body(any_of(bodies), is_object, example));
        }
        out.insert("responses", self.responses(operation, &comment, &place));
        Value::Object(out)
    }

    fn path_parameters(&mut self, operation: &Operation, comment: &Comment, place: &str) -> Vec<Value> {
        let known = operation.params.map(|params| self.properties(params)).unwrap_or_default();
        let segments = operation.pattern.split('/').filter_map(|segment| segment.strip_prefix([':', '*']));
        segments
            .map(|name| {
                let property = known.iter().find(|property| property.name == name);
                let schema = property.map(|property| self.schema(property.ty, place));
                let schema = schema.unwrap_or_else(|| object([("type", text("string"))]));
                parameter((name, "path"), true, schema, comment)
            })
            .collect()
    }

    /// The parameters of a query: the properties of its type, or those of each type of a union.
    fn query_parameters(&mut self, query: TypeId, comment: &Comment, place: &str) -> Vec<Value> {
        let members = match self.kind(query) {
            Some(Kind::Union(members)) => members,
            _ => vec![query],
        };
        let sets: Vec<Vec<Property>> = members.iter().map(|member| self.properties(*member)).collect();
        let mut names: Vec<&str> = Vec::new();
        for property in sets.iter().flatten().filter(|property| property.name.chars().all(|c| !c.is_control())) {
            if !names.contains(&property.name.as_str()) {
                names.push(&property.name);
            }
        }
        let mut out = Vec::new();
        for name in names {
            let own: Vec<&Property> = sets.iter().flatten().filter(|property| property.name == name).collect();
            let is_required =
                own.len() == sets.len() && own.iter().all(|property| !property.optional && !self.may_lack(property.ty));
            let schemas = own.iter().map(|property| self.schema(property.ty, place)).collect();
            out.push(parameter((name, "query"), is_required, any_of(schemas), comment));
        }
        out
    }

    fn responses(&mut self, operation: &Operation, comment: &Comment, place: &str) -> Value {
        let mut answers = operation.answers.clone();
        let reads = operation.params.is_some() || !operation.queries.is_empty() || !operation.bodies.is_empty();
        let own = [(reads, BAD_REQUEST), (!operation.bodies.is_empty(), UNSUPPORTED)];
        for status in own.into_iter().filter(|(is_there, _)| *is_there).map(|(_, status)| Some(status)) {
            let answer = Answer { status, content: Some(Content::Problem) };
            if !answers.contains(&answer) {
                answers.push(answer);
            }
        }
        if operation.answers.is_empty() {
            answers.insert(0, Answer { status: None, content: None });
        }
        let statuses: BTreeSet<Option<u16>> = answers.iter().map(|answer| answer.status).collect();
        let mut out = Object::new();
        for status in statuses {
            let same: Vec<Option<Content>> =
                answers.iter().filter(|answer| answer.status == status).map(|answer| answer.content).collect();
            let name = status.map_or_else(|| DEFAULT.to_owned(), |status| status.to_string());
            out.insert(name, self.response(status, &same, comment, place));
        }
        Value::Object(out)
    }

    /// The answer of a status, with every content that it may have.
    fn response(&mut self, status: Option<u16>, all: &[Option<Content>], comment: &Comment, place: &str) -> Value {
        let is_good = status.is_none_or(|status| (200..300).contains(&status));
        let reason = status.map_or("The answer of the program", reason_phrase);
        let reason = if reason.is_empty() { "The answer of the program" } else { reason };
        let said = comment.returns.as_deref().filter(|_| is_good).unwrap_or(reason);
        let mut contents = Object::new();
        let schemas: Vec<Value> = all
            .iter()
            .filter_map(|content| match content {
                Some(Content::Json(ty)) => Some(self.schema(*ty, place)),
                _ => None,
            })
            .collect();
        if !schemas.is_empty() {
            let example = comment.answer_example.as_deref().filter(|_| is_good);
            contents.insert(JSON, content(any_of(schemas), example));
        }
        for one in all.iter().flatten() {
            let (kind, schema) = match one {
                Content::Json(_) => continue,
                Content::Text => ("text/plain", object([("type", text("string"))])),
                Content::Html => ("text/html", object([("type", text("string"))])),
                Content::Problem => (PROBLEM_JSON, reference(PROBLEM)),
                Content::Unknown => ("*/*", object([])),
            };
            contents.insert(kind, content(schema, None));
        }
        let mut out = Object::new();
        out.insert("description", text(said));
        if !contents.is_empty() {
            out.insert("content", Value::Object(contents));
        }
        Value::Object(out)
    }

    fn asked(&mut self, ty: TypeId) -> Option<Asked> {
        asked_with(&self.operations.analysis.checked.program, &mut self.types, ty, Classes::Taken).ok()
    }

    fn kind(&mut self, ty: TypeId) -> Option<Kind> {
        self.asked(ty).map(|asked| asked.kind)
    }

    /// The properties of an object type; none for any other type.
    fn properties(&mut self, ty: TypeId) -> Vec<Property> {
        match self.kind(ty) {
            Some(Kind::Object(properties)) => properties,
            _ => Vec::new(),
        }
    }

    /// Whether `undefined` is a value of `ty`.
    fn may_lack(&mut self, ty: TypeId) -> bool {
        match self.kind(ty) {
            Some(Kind::Union(members)) => members.iter().any(|member| self.kind(*member) == Some(Kind::Undefined)),
            kind => matches!(kind, Some(Kind::Undefined | Kind::Unknown)),
        }
    }

    /// The schema of a type. One of a type without a form in JSON takes anything, and a warning says it.
    fn schema(&mut self, ty: TypeId, place: &str) -> Value {
        match self.schemas.members_of(&self.operations.analysis.checked.program, &mut self.types, ty) {
            Ok(members) => value_of(&members),
            Err(wrong) => {
                let shown = self.types.display(wrong);
                self.warnings.push(format!("`{place}`: a value of the type `{shown}` has no schema"));
                object([])
            }
        }
    }
}

/// The value of the members of a schema.
fn value_of(members: &str) -> Value {
    parse(format!("{{{members}}}").as_bytes()).unwrap_or_else(|_| object([]))
}

/// The schema of a value that is of one of several.
fn any_of(mut schemas: Vec<Value>) -> Value {
    if schemas.len() == 1 { schemas.remove(0) } else { object([("anyOf", Value::Array(schemas))]) }
}

fn parameter((name, place): (&str, &str), is_required: bool, schema: Value, comment: &Comment) -> Value {
    let mut out = Object::new();
    out.insert("name", text(name));
    out.insert("in", text(place));
    if let Some((_, said)) = comment.params.iter().find(|(own, _)| own == name) {
        out.insert("description", text(said));
    }
    if is_required {
        out.insert("required", Value::Bool(true));
    }
    out.insert("schema", schema);
    Value::Object(out)
}

/// A body in JSON, which a form may send too when it is an object.
fn request_body(schema: Value, is_object: bool, example: Option<&str>) -> Value {
    let mut contents = Object::new();
    for form in FORMS.into_iter().filter(|_| is_object) {
        contents.insert(form, content(schema.clone(), None));
    }
    let mut all = Object::new();
    all.insert(JSON, content(schema, example));
    for (name, one) in contents.iter() {
        all.insert(name, one.clone());
    }
    object([("content", Value::Object(all)), ("required", Value::Bool(true))])
}

/// The start of the comment of what a module of the graph exports as `name`.
fn place_of(operations: &Operations, module: usize, name: &str) -> u32 {
    start_of(&operations.analysis, module, name)
}
