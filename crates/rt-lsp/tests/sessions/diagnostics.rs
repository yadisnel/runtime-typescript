//! What a session publishes, and the code actions over it.

use crate::support::{Project, edited, edits, over, string};
use rt_json_core::Value;
use rt_lsp::language::Projects;
use rt_lsp::message::object;
use rt_lsp::overlay::{Document, Overlay};
use rt_lsp::server::Language as _;

/// A key that the type does not know, as in section 4.3 of the design.
const KEYED: &str = "export function count(words: string[]): number {\n  var seen: any = 1;\n  return words.length + Number(seen);\n}\n";

fn actions(project: &Project, path: &str, range: Value, only: &[&str]) -> (&'static str, Value) {
    let only = Value::Array(only.iter().map(|kind| (*kind).into()).collect());
    let context = object([("diagnostics", Value::Array(Vec::new())), ("only", only)]);
    let params = object([("textDocument", project.document(path)), ("range", range), ("context", context)]);
    ("textDocument/codeAction", params)
}

#[test]
fn what_is_found_is_that_of_the_editor_and_not_that_of_the_disk() {
    let project = Project::new(&[("src/main.ts", "export const a: number = 1;\n")]);
    let text = "/* 𝒳 */ export const a: number = \"one\";\n";
    let session = project.session(&[("src/main.ts", text)], &[]);
    let uri = project.uri("src/main.ts");
    let found = session.diagnostics(&uri).expect("diagnostics");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(string(&found[0], "code"), "type::not-assignable");
    assert_eq!(string(&found[0], "source"), "rt");
    assert_eq!(found[0].get("severity"), Some(&1_i64.into()));
    assert_eq!(session.found(&uri, text)[0].1, "a", "the units are those of UTF-16");
}

#[test]
fn the_findings_of_the_rules_are_there_and_those_of_the_modules_it_reaches() {
    let project = Project::new(&[
        ("src/main.ts", "import { one } from \"./one\";\nexport const two = one;\n"),
        ("src/one.ts", "export const one: number = \"\";\n"),
    ]);
    let text = "import { one } from \"./one\";\nimport { three } from \"./one\";\nexport const two = one;\n";
    let session = project.session(&[("src/main.ts", text)], &[]);
    let codes: Vec<String> = session.found(&project.uri("src/main.ts"), text).into_iter().map(|f| f.0).collect();
    assert!(codes.iter().any(|code| code.starts_with("lint::")), "{codes:?}");
    assert_eq!(session.diagnostics(&project.uri("src/one.ts")).map(<[Value]>::len), Some(1));
}

#[test]
fn a_file_no_entry_point_reaches_is_checked_when_it_is_open() {
    let project = Project::new(&[("src/main.ts", "export const a = 1;\n"), ("src/lone.ts", "")]);
    let text = "export const b: string = 1;\n";
    let session = project.session(&[("src/lone.ts", text)], &[]);
    assert_eq!(session.found(&project.uri("src/lone.ts"), text)[0].0, "type::not-assignable");
}

#[test]
fn a_manifest_that_is_wrong_has_its_diagnostics() {
    let project = Project::new(&[("src/main.ts", "export const a = 1;\n")]);
    let text = "[package]\nname = 1\nversion = \"1.0.0\"\n";
    let session = project.session(&[("rt.toml", text), ("src/main.ts", "export const a = 1;\n")], &[]);
    let found = session.found(&project.uri("rt.toml"), text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].1, "1");
}

#[test]
fn a_file_out_of_any_project_has_nothing_and_the_log_says_it_once() {
    let folder = std::env::temp_dir().join(format!("rt-lsp-none-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder");
    let file = folder.join("a.ts");
    let project = Project::new(&[]);
    let outside = format!("../{}/a.ts", folder.file_name().expect("a name").to_string_lossy());
    let formatting = object([("textDocument", project.document(&outside)), ("options", object([]))]);
    let requests = [
        ("textDocument/hover", object([("textDocument", project.document(&outside))])),
        ("textDocument/formatting", formatting),
    ];
    let session = project.session(&[(&outside, "var a: string = 1;")], &requests);
    std::fs::remove_dir_all(&folder).expect("the folder");
    assert_eq!(session.diagnostics(&project.uri(&outside)), None, "{}", file.display());
    assert_eq!(session.result(1), &Value::Null);
    assert_eq!(session.result(2), &Value::Null);
    let lines = session.log().iter().filter(|line| line.contains("rt.toml")).count();
    assert_eq!(lines, 1, "{:?}", session.log());
}

#[test]
fn an_action_makes_the_rewrite_of_a_diagnostic() {
    let project = Project::new(&[("src/main.ts", KEYED)]);
    let uri = project.uri("src/main.ts");
    let here = actions(&project, "src/main.ts", over(KEYED, "any"), &[]);
    let elsewhere = actions(&project, "src/main.ts", over(KEYED, "return"), &[]);
    let refactor = actions(&project, "src/main.ts", over(KEYED, "any"), &["refactor"]);
    let session = project.session(&[("src/main.ts", KEYED)], &[here, elsewhere, refactor]);
    let found = session.result(1).as_array().expect("actions");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(string(&found[0], "kind"), "quickfix");
    assert!(!string(&found[0], "title").is_empty());
    assert_eq!(
        found[0].get("diagnostics").and_then(Value::as_array).map(|d| string(&d[0], "code")),
        Some("strict::any".to_owned())
    );
    let edit = found[0].get("edit").expect("an edit");
    assert_eq!(edited(KEYED, edits(edit, &uri)), KEYED.replace("any", "unknown"));
    assert_eq!(session.result(2).as_array().map(<[Value]>::len), Some(0));
    assert_eq!(session.result(3).as_array().map(<[Value]>::len), Some(0), "the editor asks for another kind");
}

#[test]
fn the_imports_are_put_in_order_without_those_nobody_uses() {
    let one = ("src/one.ts", "export const a = 1;\nexport const b = 2;\nexport const c = 3;\n");
    let two = ("src/two.ts", "export const d = 4;\n");
    let text = "// The head.\nimport { d } from \"./two\";\nimport { c, a, b } from \"./one\";\n\nexport const sum = a + d + c;\n";
    let project = Project::new(&[("src/main.ts", text), one, two]);
    let asked = actions(&project, "src/main.ts", over(text, "sum"), &["source.organizeImports"]);
    let session = project.session(&[("src/main.ts", text)], &[asked]);
    let found = session.result(1).as_array().expect("actions");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(string(&found[0], "kind"), "source.organizeImports");
    assert_eq!(
        edited(text, edits(found[0].get("edit").expect("an edit"), &project.uri("src/main.ts"))),
        "// The head.\nimport { a, c } from \"./one\";\nimport { d } from \"./two\";\n\nexport const sum = a + d + c;\n"
    );
}

/// A file after its imports are put in order.
fn organized(text: &str) -> String {
    let one = ("src/one.ts", "export const a = 1;\n");
    let two = ("src/two.ts", "export const d = 4;\n");
    let project = Project::new(&[("src/main.ts", text), one, two]);
    let asked = actions(&project, "src/main.ts", over(text, "sum"), &["source.organizeImports"]);
    let session = project.session(&[("src/main.ts", text)], &[asked]);
    let found = session.result(1).as_array().expect("actions");
    let edit = found.first().map(|action| action.get("edit").expect("an edit"));
    edit.map_or_else(|| text.to_owned(), |edit| edited(text, edits(edit, &project.uri("src/main.ts"))))
}

#[test]
fn a_comment_after_an_import_goes_with_it() {
    let sum = "\nexport const sum = a + d;\n";
    let (one, two) = ("import { a } from \"./one\";", "import { d } from \"./two\";");
    let text = format!("{two} // the second\n// On its own.\n{one} /* the first */ // of all\n{sum}");
    let want = format!("// On its own.\n{one} /* the first */ // of all\n{two} // the second\n{sum}");
    assert_eq!(organized(&text), want);
    let text = format!("{two} /* in two\n   lines */\n{one}\n{sum}");
    assert_eq!(organized(&text), format!("{one}\n{two} /* in two\n   lines */\n{sum}"));
}

#[test]
fn the_lines_of_the_imports_end_as_those_of_the_file() {
    let (one, two) = ("import { a } from \"./one\";\r\n", "import { d } from \"./two\";\r\n");
    let sum = "\r\nexport const sum = a + d;\r\n";
    assert_eq!(organized(&format!("{two}{one}{sum}")), format!("{one}{two}{sum}"));
    let apart = format!("{two}\r\n{one}{sum}");
    assert_eq!(organized(&apart), apart, "an empty line ends a group");
}

/// What is found in a file that has changed, without the rest of its project, and then with it.
fn both(project: &Project, path: &str, text: &str) -> (Option<Vec<String>>, Vec<String>) {
    let real = rt_lsp::uri::path(&project.uri(path)).expect("a path");
    let documents = Overlay::default().with(&real, Document { version: 1, text: text.to_owned() });
    let codes = |found: &[Value]| found.iter().map(|d| string(d, "code")).collect::<Vec<_>>();
    let mut language = Projects::default();
    let alone = language.glance(&real, &documents).map(|(uri, found)| {
        assert_eq!(uri, project.uri(path));
        codes(&found)
    });
    let whole = language.check(&documents).files;
    let own = whole.iter().find(|(uri, _)| *uri == project.uri(path)).map(|(_, found)| codes(found));
    (alone, own.unwrap_or_default())
}

#[test]
fn a_changed_file_is_checked_with_what_it_imports_before_its_project() {
    let project = Project::new(&[
        ("src/main.ts", "import { one } from \"./one\";\nexport const two: number = one;\n"),
        ("src/one.ts", "import { zero } from \"./zero\";\nexport const one = zero;\n"),
        ("src/zero.ts", "export const zero = 0;\n"),
    ]);
    let not_assignable = "type::not-assignable".to_owned();
    // The type of an import is known, and the rules run.
    let text = "import { zero } from \"./zero\";\nexport const one: string = zero;\nconst spare = 1;\n";
    let (alone, whole) = both(&project, "src/one.ts", text);
    let alone = alone.expect("a check");
    assert!(alone.contains(&not_assignable) && alone.iter().any(|code| code.starts_with("lint::")), "{alone:?}");
    assert_eq!(alone, whole);
    // What nobody uses is known when the whole project is.
    let text = "import { zero } from \"./zero\";\nexport const one = zero;\nexport const spare = 1;\n";
    let (alone, whole) = both(&project, "src/one.ts", text);
    assert_eq!((alone, whole.len()), (Some(Vec::new()), 1), "{whole:?}");
    assert_eq!(both(&project, "rt.toml", "[package]\nname = 1\nversion = \"1.0.0\"\n").0, None);
}

#[test]
fn the_folders_above_those_of_the_editor_say_nothing_of_a_file() {
    let mut language = Projects::default();
    language.open(vec!["/w/dist/app".into(), "/w/.trees/site".into()]);
    for path in ["/w/dist/app/src/a.ts", "/w/.trees/site/rt.toml"] {
        assert!(language.reads(path), "{path}");
    }
    for path in ["/w/dist/app/dist/a.css", "/w/.trees/site/.git/HEAD", "/w/dist/apple/src/a.ts"] {
        assert!(!language.reads(path), "{path}");
    }
}

#[test]
fn the_files_that_rt_writes_are_not_those_of_a_check() {
    let language = Projects::default();
    for path in ["/p/src/a.ts", "/p/rt.toml", "/p/src/a/photo.avif", "/p/.rt/types/crate/hash.ts"] {
        assert!(language.reads(path), "{path}");
    }
    for path in ["/p/target/a.ts", "/p/.git/HEAD", "/p/.rt/build/a.json", "/p/src/.a.ts.swp", "/p/dist/a.css"] {
        assert!(!language.reads(path), "{path}");
    }
}

#[test]
fn a_request_after_a_change_sees_the_text_of_every_open_document() {
    let project = Project::new(&[
        ("src/main.ts", "export const old = 1;\n"),
        ("src/one.ts", "export const one = 1;\n"),
        ("src/lone.ts", "export const before = 1;\n"),
    ]);
    let main = "import { renamed } from \"./one\";\nexport const two = renamed;\nexport const three = aft;\n";
    let texts = [
        ("src/main.ts", main),
        ("src/one.ts", "export const renamed = 1;\n"),
        ("src/lone.ts", "export const after = 1;\n"),
    ];
    let documents = texts.iter().fold(Overlay::default(), |documents, (path, text)| {
        let path = rt_lsp::uri::path(&project.uri(path)).expect("a path");
        documents.with(&path, Document { version: 1, text: (*text).to_owned() })
    });
    let mut language = Projects::default();
    let mut ask = |method: &str, needle: &str| {
        let at = over(main, needle).get("end").expect("a position").clone();
        let params = object([("textDocument", project.document("src/main.ts")), ("position", at)]);
        language.answer(method, &params, &documents).expect("a method").expect("a result")
    };
    let places = ask("textDocument/definition", "= renamed");
    assert_eq!(places.as_array().map(|places| string(&places[0], "uri")), Some(project.uri("src/one.ts")));
    let names = ask("textDocument/completion", "= aft");
    let names: Vec<String> = names.as_array().expect("a list").iter().map(|item| string(item, "label")).collect();
    assert!(names.contains(&"after".to_owned()) && !names.contains(&"before".to_owned()), "{names:?}");
}

#[test]
fn a_file_checked_by_the_interfaces_of_its_imports_has_the_errors_of_the_whole_project() {
    let shapes = r#"export class Box<T> {
  readonly held: T;
  constructor(held: T) {
    this.held = held;
  }
  get(): T {
    return this.held;
  }
  size() {
    return 1;
  }
}
export function isText(value: string | number): value is string {
  return typeof value === "string";
}
export function doubled(value: number) {
  return value * 2;
}
export function written(value: number): string {
  return `${value}`;
}
export const limit: number = 10;
export const pair = { left: 1, right: "a" };
"#;
    let text = r#"import { Box, doubled, isText, limit, pair, written } from "./shapes";
export function use(value: string | number): string {
  return isText(value) ? value : written(value);
}
export const right = [new Box(1).get() + doubled(limit), new Box("a").size() + pair.left];
export const a: string = new Box(1).get();
export const b: string = new Box(1).size();
export const c: string = doubled(limit);
export const d: number = written(limit);
export const e: string = limit;
export const f: number = pair.right;
"#;
    let project = Project::new(&[("src/main.ts", text), ("src/shapes.ts", shapes)]);
    let (alone, whole) = both(&project, "src/main.ts", text);
    assert_eq!(alone.as_ref(), Some(&whole));
    assert_eq!(whole.iter().filter(|code| *code == "type::not-assignable").count(), 6, "{whole:?}");
}
