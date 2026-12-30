//! `rt doc --openapi` as a program (062 FR-005), against the official schema of the documents of `OpenAPI` 3.1.

#[path = "openapi/schema.rs"]
mod schema;
mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use rt_json_core::{Value, parse};
use support::{Project, Ran};

const ROUTE: &str = r#"import { type Ctx, HttpError } from "rt:http";

interface Pet {
  readonly id: i32;
  readonly name: string;
  readonly born?: Date;
  readonly parents: readonly Pet[];
}

/**
 * Gives a pet. It has its parents too.
 * @param id its number
 * @returns the pet
 * @example
 * ```json
 * {"id":1,"name":"Laika","parents":[]}
 * ```
 */
export function GET(ctx: Ctx<{ id: i32 }>): Response {
  if (ctx.params.id > 9) {
    throw new HttpError(404, "There is no pet");
  }
  const pet: Pet = { id: ctx.params.id, name: "Laika", parents: [] };
  return ctx.json(pet);
}

/**
 * @deprecated
 * @example request
 * ```json
 * {"name":"Balto"}
 * ```
 */
export async function PUT(ctx: Ctx<{ id: i32 }>): Promise<Response> {
  const { name } = await ctx.body<{ name: string }>();
  return ctx.text(name, { status: 201 });
}
"#;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A project with a toolchain that has the standard library of the repository.
fn project(files: &[(&str, &str)]) -> Project {
    let project = Project::app(files);
    project.write("toolchain/bin/keep", b"");
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    symlink(root().join("std"), project.0.join("toolchain/std")).expect("the library");
    project
}

fn copy(from: &Path, project: &Project, to: &str) {
    for entry in fs::read_dir(from).expect("the folder") {
        let path = entry.expect("an entry").path();
        let to = format!("{to}/{}", path.file_name().expect("a name").to_string_lossy());
        if path.is_dir() {
            copy(&path, project, &to);
        } else {
            project.write(&to, &fs::read(&path).expect("the file"));
        }
    }
}

fn at<'v>(value: &'v Value, path: &[&str]) -> &'v Value {
    path.iter().fold(value, |value, name| value.get(name).unwrap_or_else(|| panic!("no `{name}` of {path:?}")))
}

fn document(text: &str) -> Value {
    let document = parse(text.as_bytes()).expect("the document is JSON");
    assert_eq!(schema::errors(&document), Vec::<String>::new(), "{text}");
    document
}

#[test]
fn the_document_of_the_example_is_right() {
    let project = project(&[]);
    copy(&root().join("examples/rest-api"), &project, "example");
    let ran = project.rt_in("example", "doc --openapi");
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    let document = document(&ran.out);
    assert_eq!(at(&document, &["info", "title"]).as_str(), Some("rest-api"));
    let paths = at(&document, &["paths"]).as_object().expect("the paths");
    let mut names: Vec<&str> = paths.iter().map(|(name, _)| name).collect();
    names.sort_unstable();
    assert_eq!(names, ["/authors/{author}/books", "/books", "/books/check", "/books/{id}"]);
    let parameters = at(&document, &["paths", "/books", "get", "parameters"]).as_array().expect("the query");
    let names: Vec<_> = parameters.iter().map(|one| at(one, &["name"]).as_str().expect("a name")).collect();
    assert_eq!(names, ["author", "from"]);
    // What the middleware of a folder answers is of its routes.
    at(&document, &["paths", "/authors/{author}/books", "get", "responses", "401"]);
    at(&document, &["paths", "/books/{id}", "get", "responses", "404", "content", "application/problem+json"]);
    let body = ["paths", "/books/check", "post", "requestBody", "content", "application/json", "schema", "required"];
    assert_eq!(at(&document, &body).as_array().map(<[Value]>::len), Some(3));
}

#[test]
fn a_comment_describes_its_operation() {
    let project = project(&[("src/routes/pets/[id].ts", ROUTE)]);
    let told = "OpenAPI document in ./api.json\n";
    assert_eq!(project.rt("doc --openapi --out api.json"), Ran::new(0, "", told));
    let document = document(&fs::read_to_string(project.0.join("api.json")).expect("the file"));
    let get = at(&document, &["paths", "/pets/{id}", "get"]);
    assert_eq!(at(get, &["operationId"]).as_str(), Some("getPetsById"));
    assert_eq!(at(get, &["summary"]).as_str(), Some("Gives a pet."));
    assert_eq!(at(get, &["description"]).as_str(), Some("Gives a pet. It has its parents too."));
    let parameter = &at(get, &["parameters"]).as_array().expect("the parameters")[0];
    assert_eq!(at(parameter, &["description"]).as_str(), Some("its number"));
    assert_eq!(at(parameter, &["schema", "type"]).as_str(), Some("integer"));
    let answer = at(get, &["responses", "200"]);
    assert_eq!(at(answer, &["description"]).as_str(), Some("the pet"));
    let content = at(answer, &["content", "application/json"]);
    assert_eq!(at(content, &["example", "name"]).as_str(), Some("Laika"));
    // A type that is inside itself is a component, and a date is a text.
    let name =
        at(content, &["schema", "$ref"]).as_str().expect("a reference").trim_start_matches("#/components/schemas/");
    let pet = at(&document, &["components", "schemas", name]);
    assert_eq!(at(pet, &["properties", "born", "format"]).as_str(), Some("date-time"));
    let put = at(&document, &["paths", "/pets/{id}", "put"]);
    assert_eq!(at(put, &["deprecated"]).as_bool(), Some(true));
    let sent = at(put, &["requestBody", "content", "application/json", "example", "name"]);
    assert_eq!(sent.as_str(), Some("Balto"));
    at(put, &["responses", "201", "content", "text/plain"]);
    at(put, &["responses", "415"]);
}

#[test]
fn a_wrong_document_does_not_pass() {
    let wrong = [
        r#"{"openapi":"3.1.1","paths":{}}"#,
        r#"{"openapi":"3.0.0","info":{"title":"a","version":"1"},"paths":{}}"#,
        r#"{"openapi":"3.1.1","info":{"title":"a","version":"1"}}"#,
        r#"{"openapi":"3.1.1","info":{"title":"a","version":"1","other":1},"paths":{}}"#,
        r#"{"openapi":"3.1.1","info":{"title":"a","version":"1"},"paths":{"/a":{"get":{"responses":{"200":{}}}}}}"#,
    ];
    for text in wrong {
        assert!(!schema::errors(&parse(text.as_bytes()).expect("JSON")).is_empty(), "{text}");
    }
}
