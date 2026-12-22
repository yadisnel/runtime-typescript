//! What runs a test or a route from the editor (064 FR-001).

use rt_json_core::Value;
use rt_lsp::message::object;

use crate::support::{Project, string, under};

/// The lenses of a file: the text under each, its title and the arguments of `rt.run`.
fn lenses(path: &str, text: &str) -> Vec<(String, String, Vec<String>)> {
    let project = Project::new(&[("src/main.ts", "export const a = 1;\n"), (path, text)]);
    let params = object([("textDocument", project.document(path))]);
    let session = project.session(&[(path, text)], &[("textDocument/codeLens", params)]);
    let each = |lens: &Value| {
        let command = lens.get("command").expect("a command");
        assert_eq!(string(command, "command"), "rt.run");
        let arguments = command.get("arguments").and_then(Value::as_array).expect("arguments");
        let arguments = arguments.iter().map(|one| one.as_str().expect("a text").to_owned()).collect();
        (under(text, lens.get("range").expect("a range")), string(command, "title"), arguments)
    };
    session.result(1).as_array().expect("a list").iter().map(each).collect()
}

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn a_test_runs_alone() {
    let text =
        "import { describe, test } from \"rt:test\";\ndescribe(\"sums\", () => {\n  test(\"1 + 1\", () => {});\n});\n";
    let run = owned(&["test", "tests/sum.test.ts", "--filter", "^1 \\+ 1$"]);
    assert_eq!(
        lenses("tests/sum.test.ts", text),
        [("test(\"1 + 1\", () => {})".to_owned(), "Run the test".to_owned(), run)]
    );
}

#[test]
fn a_route_runs_and_is_debugged() {
    let text = "export function GET(): string {\n  return \"a\";\n}\nexport function other(): void {}\n";
    let of = |title: &str, arguments: &[&str]| ("GET".to_owned(), title.to_owned(), owned(arguments));
    assert_eq!(
        lenses("src/routes/users/[id].ts", text),
        [of("Run GET /users/:id", &["dev"]), of("Debug GET /users/:id", &["dev", "--inspect"])]
    );
}

#[test]
fn a_file_without_tests_or_routes_has_none() {
    assert_eq!(lenses("src/other.ts", "export function GET(): void {}\n"), []);
}
