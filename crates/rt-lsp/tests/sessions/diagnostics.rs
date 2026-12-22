//! What a session publishes, and the code actions over it (064 FR-002, FR-004).

use crate::support::{Project, edited, edits, over, string};
use rt_json_core::Value;
use rt_lsp::message::object;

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
