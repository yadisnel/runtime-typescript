//! What the files of the routes say in an editor: the paths of a redirect, and the parameter of a path that changes its
//! name. The server is that of a toolchain with the standard library.

use std::fs;
use std::io::{Cursor, Write as _};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Stdio};

use rt_json_core::Value;
use rt_lsp::message::{object, read, write};
use rt_lsp::overlay;
use rtc_diag::source_map::LineIndex;

use crate::own_rt;
use crate::support::Project;

/// The edits of each text, by its path, and the paths of a move.
type Renamed = (Vec<(String, Vec<Value>)>, (String, String));

const USER: &str = "import type { Ctx } from \"rt:http\";\n\nexport function GET(ctx: Ctx<{ id: string }>): Response {\n  return new Response(ctx.params.id);\n}\n";
const POSTS: &str = "import type { Ctx } from \"rt:http\";\n\nexport function GET(ctx: Ctx<{ id: string; post: string }>): Response {\n  const { id, post } = ctx.params;\n  return new Response(id + post);\n}\n";
const HOME: &str = "import { GET as user } from \"./users/[id].ts\";\n\nexport { user as GET };\n";

fn project() -> Project {
    installed(Project::app(&[
        ("src/routes/index.ts", HOME),
        ("src/routes/users/[id].ts", USER),
        ("src/routes/teams/[id]/[post].ts", POSTS),
        ("src/routes/teams/[id]/index.ts", USER),
    ]))
}

/// Installs a toolchain with the library of the repository in the folder of a project.
fn installed(project: Project) -> Project {
    fs::create_dir_all(project.0.join("toolchain/bin")).expect("the folder");
    let program = project.0.join("toolchain/bin/rt");
    own_rt::put(&program);
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std").canonicalize().expect("the library");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    project
}

fn uri(project: &Project, path: &str) -> String {
    rt_lsp::uri::of(project.0.join(path).to_str().expect("UTF-8"))
}

fn string(value: &Value, name: &str) -> String {
    value.get(name).and_then(Value::as_str).unwrap_or_else(|| panic!("no `{name}` in {value:?}")).to_owned()
}

fn at(text: &str, needle: &str) -> Value {
    let offset = text.find(needle).expect("the needle");
    overlay::position(&LineIndex::new(text), u32::try_from(offset).expect("a short text"))
}

/// A text after its edits.
fn edited(text: &str, edits: &[Value]) -> String {
    let index = LineIndex::new(text);
    let place = |edit: &Value| overlay::bytes(&index, edit.get("range").expect("a range")).expect("a right range");
    let mut edits: Vec<_> = edits.iter().map(|edit| (place(edit), string(edit, "newText"))).collect();
    edits.sort();
    edits.iter().rev().fold(text.to_owned(), |text, ((start, end), new)| {
        [&text[..*start as usize], new, &text[*end as usize..]].concat()
    })
}

/// The answer to a request about the place of `needle` in a document that is open.
fn ask(project: &Project, method: &str, (path, text, needle): (&str, &str, &str), more: &[(&str, &str)]) -> Value {
    let sent = |id: Option<i64>, method: &str, params: Value| {
        let id = id.map(|id| ("id", id.into()));
        object([("jsonrpc", "2.0".into()), ("method", method.into()), ("params", params)].into_iter().chain(id))
    };
    let document = [("uri", uri(project, path).into())];
    let open = [("languageId", "typescript".into()), ("version", 1_i64.into()), ("text", text.into())];
    let place = [("textDocument", object(document.clone())), ("position", at(text, needle))];
    let more = more.iter().map(|(name, value)| (*name, (*value).into()));
    let messages = [
        sent(Some(0), "initialize", object([])),
        sent(None, "textDocument/didOpen", object([("textDocument", object(document.into_iter().chain(open)))])),
        sent(Some(1), method, object(place.into_iter().chain(more))),
        sent(Some(2), "shutdown", Value::Null),
        sent(None, "exit", Value::Null),
    ];
    let mut server = Command::new(project.0.join("toolchain/bin/rt"));
    let mut child = server.arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("the server starts");
    let mut input = Vec::new();
    for message in &messages {
        write(&mut input, message).expect("a message");
    }
    child.stdin.take().expect("an input").write_all(&input).expect("the messages");
    let mut output = Cursor::new(child.wait_with_output().expect("the server ends").stdout);
    let next = || read(&mut output).expect("the output").map(|text| rt_json_core::parse(&text).expect("JSON"));
    std::iter::from_fn(next).find(|answer| answer.get("id") == Some(&1_i64.into())).expect("an answer")
}

fn result(answer: &Value) -> &Value {
    answer.get("result").unwrap_or_else(|| panic!("no result: {answer:?}"))
}

/// The edit of a rename of the first `needle` of a file: the edits of each text, and the paths that move.
fn renamed(file: (&str, &str, &str), name: &str) -> Renamed {
    renamed_in(&project(), file, name)
}

fn renamed_in(project: &Project, file: (&str, &str, &str), name: &str) -> Renamed {
    let answer = ask(project, "textDocument/rename", file, &[("newName", name)]);
    let changes = result(&answer).get("documentChanges").and_then(Value::as_array).expect("the changes");
    let (last, texts) = changes.split_last().expect("a move");
    assert_eq!(string(last, "kind"), "rename");
    let folder = project.0.to_str().expect("UTF-8").to_owned() + "/";
    let short = |uri: &str| {
        let path = rt_lsp::uri::path(uri).expect("a path");
        path.strip_prefix(&folder).unwrap_or_else(|| panic!("{path} is not in {folder}")).to_owned()
    };
    let one = |change: &Value| {
        let uri = string(change.get("textDocument").expect("a document"), "uri");
        (short(&uri), change.get("edits").and_then(Value::as_array).expect("the edits").to_vec())
    };
    (texts.iter().map(one).collect(), (short(&string(last, "oldUri")), short(&string(last, "newUri"))))
}

fn pair(from: &str, to: &str) -> (String, String) {
    (from.to_owned(), to.to_owned())
}

#[test]
fn a_parameter_of_a_route_moves_its_file_and_the_imports_of_it() {
    let (texts, moved) = renamed(("src/routes/users/[id].ts", USER, "id: string"), "user");
    assert_eq!(moved, pair("src/routes/users/[id].ts", "src/routes/users/[user].ts"));
    let files: Vec<&str> = texts.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(files, ["src/routes/index.ts", "src/routes/users/[id].ts"]);
    assert_eq!(edited(HOME, &texts[0].1), HOME.replace("[id]", "[user]"));
    assert_eq!(edited(USER, &texts[1].1), USER.replace("{ id:", "{ user:").replace("params.id", "params.user"));
}

#[test]
fn a_parameter_of_a_folder_changes_in_every_route_of_it() {
    let (texts, moved) = renamed(("src/routes/teams/[id]/[post].ts", POSTS, "id: string"), "team");
    assert_eq!(moved, pair("src/routes/teams/[id]", "src/routes/teams/[team]"));
    let files: Vec<&str> = texts.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(files, ["src/routes/teams/[id]/[post].ts", "src/routes/teams/[id]/index.ts"]);
    let posts = POSTS.replace("{ id: string", "{ team: string").replace("{ id, post }", "{ team: id, post }");
    assert_eq!(edited(POSTS, &texts[0].1), posts);
    assert_eq!(edited(USER, &texts[1].1), USER.replace("{ id:", "{ team:").replace("params.id", "params.team"));
}

#[test]
fn an_import_of_a_file_beside_the_folder_that_moves_stays() {
    let home = "import { GET as user } from \"./users/[id].ts\";\nimport { GET as posts } from \"./users/[id]/posts.ts\";\n\nexport { user as GET, posts as POST };\n";
    let lazy = "export async function GET(): Promise<Response> {\n  const posts = await import(\"./users/[id]/posts.ts\");\n  return new Response(typeof posts.GET);\n}\n";
    let project = installed(Project::app(&[
        ("src/routes/index.ts", home),
        ("src/routes/late.ts", lazy),
        ("src/routes/users/[id].ts", USER),
        ("src/routes/users/[id]/posts.ts", USER),
    ]));
    let (texts, moved) = renamed_in(&project, ("src/routes/users/[id]/posts.ts", USER, "id: string"), "user");
    assert_eq!(moved, pair("src/routes/users/[id]", "src/routes/users/[user]"));
    let files: Vec<&str> = texts.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(files, ["src/routes/index.ts", "src/routes/late.ts", "src/routes/users/[id]/posts.ts"]);
    assert_eq!(edited(home, &texts[0].1), home.replace("[id]/", "[user]/"));
    assert_eq!(edited(lazy, &texts[1].1), lazy.replace("[id]", "[user]"));
}

#[test]
fn a_parameter_takes_no_path_that_another_route_has() {
    let project = project();
    project.write("src/routes/users/[user].ts", b"export function GET(): Response {\n  return new Response();\n}\n");
    let file = ("src/routes/users/[id].ts", USER, "id: string");
    let answer = ask(&project, "textDocument/rename", file, &[("newName", "user")]);
    let error = answer.get("error").map(|error| string(error, "message"));
    assert_eq!(error.as_deref(), Some("there is already a `src/routes/users/[user].ts`"));
}

#[test]
fn a_redirect_gives_the_paths_of_the_routes() {
    let of = |marked: &str| {
        let text = marked.replace('|', "");
        let needle = &marked[marked.find('|').expect("a mark") + 1..];
        let answer = ask(&project(), "textDocument/completion", ("src/routes/old.ts", &text, needle), &[]);
        let found = result(&answer).as_array().expect("a list").to_vec();
        found.iter().map(|item| (string(item, "label"), item.clone(), text.clone())).collect::<Vec<_>>()
    };
    let route = |call: &str| {
        format!(
            "import type {{ Ctx }} from \"rt:http\";\n\nexport function GET(ctx: Ctx<object>): Response {{\n  return {call};\n}}\n"
        )
    };
    let found = of(&route("ctx.redirect(\"/us|\")"));
    let names: Vec<&str> = found.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(names, ["/", "/old", "/teams/:id", "/teams/:id/:post", "/users/:id"]);
    let (_, item, text) = found.last().expect("a route");
    let edits = [item.get("textEdit").expect("an edit").clone()];
    assert_eq!(edited(text, &edits), route("ctx.redirect(\"/users/:id\")"));
    assert_eq!(string(item, "detail"), "src/routes/users/[id].ts");
    assert!(of(&route("new Response(\"/us|\")")).is_empty());
}

#[test]
fn a_translation_gives_the_keys_of_the_messages() {
    let of = |marked: &str| {
        let text = marked.replace('^', "");
        let needle = &marked[marked.find('^').expect("a mark") + 1..];
        let answer = ask(&project(), "textDocument/completion", ("src/routes/old.ts", &text, needle), &[]);
        let found = result(&answer).as_array().expect("a list").to_vec();
        found.iter().map(|item| (string(item, "label"), item.clone(), text.clone())).collect::<Vec<_>>()
    };
    let module = |call: &str| {
        format!(
            "import {{ defineMessages }} from \"rt:i18n\";\n\n\
             const messages = defineMessages({{ title: \"Hi\", cart: {{ empty: \"Empty\", pay: \"Pay\" }} }}, {{}});\n\
             function side(name: \"left\" | \"right\"): string {{\n  return name;\n}}\n\
             export const text = {call};\n"
        )
    };
    let found = of(&module("messages.t(\"cart.p^\")"));
    let names: Vec<&str> = found.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(names, ["cart.empty", "cart.pay", "title"]);
    let (_, item, text) = &found[1];
    let edits = [item.get("textEdit").expect("an edit").clone()];
    assert_eq!(edited(text, &edits), module("messages.t(\"cart.pay\")"));
    let sides: Vec<String> = of(&module("side(\"^\")")).into_iter().map(|(name, ..)| name).collect();
    assert_eq!(sides, ["left", "right"]);
}
