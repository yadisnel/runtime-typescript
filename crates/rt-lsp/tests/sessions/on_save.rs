//! Formatting and linting when a file is saved (063 FR-006).

use std::time::Instant;

use crate::support::{Project, edited, string};
use rt_json_core::Value;
use rt_lsp::language::Projects;
use rt_lsp::message::object;
use rt_lsp::overlay::{Document, Overlay};
use rt_lsp::server::Language as _;

fn format(project: &Project, path: &str) -> (&'static str, Value) {
    let options = object([("tabSize", 2_i64.into()), ("insertSpaces", true.into())]);
    ("textDocument/formatting", object([("textDocument", project.document(path)), ("options", options)]))
}

#[test]
fn a_file_is_formatted_with_the_fewest_changes() {
    let text = "export const a = 1;\nexport const b   =  [1,2];\nexport const c = 3;\n";
    let project = Project::new(&[("src/main.ts", text)]);
    let session = project.session(&[("src/main.ts", text)], &[format(&project, "src/main.ts")]);
    let made = session.result(1).as_array().expect("edits");
    assert_eq!(edited(text, made), "export const a = 1;\nexport const b = [1, 2];\nexport const c = 3;\n");
    assert!(string(&made[0], "newText").len() < 20, "only what changes: {made:?}");
}

#[test]
fn a_file_in_its_style_has_no_changes_and_one_that_does_not_parse_has_none_either() {
    let (right, wrong) = ("export const a = 1;\n", "export const = ;\n");
    let project = Project::new(&[("src/main.ts", right), ("src/wrong.ts", wrong)]);
    let asked = [format(&project, "src/main.ts"), format(&project, "src/wrong.ts")];
    let session = project.session(&[("src/main.ts", right), ("src/wrong.ts", wrong)], &asked);
    assert_eq!(session.result(1), &Value::Array(Vec::new()));
    assert_eq!(session.result(2), &Value::Null);
}

/// A file of 1,000 lines that the formatter changes and the rules look at.
fn long() -> String {
    let function = |n: usize| {
        format!(
            "export function step{n}(values: readonly number[]): number {{\n  let total = {n};\n  for (const value of values) {{\n    if (value % 2 === 0) {{\n      total += value*{n};\n    }} else {{\n      total -= value;\n    }}\n  }}\n  return total;\n}}\n\n"
        )
    };
    let functions: String = (0..83).map(function).collect();
    format!("{functions}export const all = [step0, step1];\n// 2\n// 3\n// 4\n")
}

/// The time a save takes, the least of several: the others count what the machine does meanwhile.
#[test]
fn a_file_of_a_thousand_lines_is_formatted_and_linted_in_time() {
    let text = long();
    assert_eq!(text.lines().count(), 1_000);
    let project = Project::new(&[("src/main.ts", &text)]);
    let path = rt_lsp::uri::path(&project.uri("src/main.ts")).expect("a path");
    let (method, params) = format(&project, "src/main.ts");
    let mut language = Projects::default();
    let save = |version: i64| {
        let documents = Overlay::default().with(&path, Document { version, text: text.clone() });
        let started = Instant::now();
        let edits = language.answer(method, &params, &documents).expect("a method").expect("a result");
        let found = language.check(&documents);
        let took = started.elapsed();
        assert!(edits.as_array().is_some_and(|edits| !edits.is_empty()));
        assert_eq!(found.notes, Vec::<String>::new());
        took
    };
    let least = (1..=5).map(save).min().expect("a save");
    // Without optimization the code takes some ten times as long.
    let limit = if cfg!(debug_assertions) { 500 } else { 50 };
    assert!(least.as_millis() < limit, "{least:?}");
}
