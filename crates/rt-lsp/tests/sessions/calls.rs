//! The help of a call and the hints between the text.

use crate::support::{Project, at, over, string};
use rt_json_core::Value;
use rt_lsp::message::object;

const MAIN: &str = "function pad(text: string, width: number, ...marks: string[]): string {\n  return text + width + marks.join(\"\");\n}\nclass Box {\n  constructor(side: number) {\n    this.side = side;\n  }\n  side: number;\n}\nconst width = pad(\"a\", 3, \"x\", \"y\").length;\nconst box = new Box(4);\nconst doubled = [1, 2].map((one) => one * 2);\nconst named: string = pad(named2(), width);\nfunction named2(): string {\n  return \"b\";\n}\nexport { box, doubled, named };\n";

fn ask(method: &str, more: Vec<(&'static str, Value)>) -> Value {
    let project = Project::new(&[("src/main.ts", MAIN)]);
    let params = object([("textDocument", project.document("src/main.ts"))].into_iter().chain(more));
    project.session(&[("src/main.ts", MAIN)], &[(method, params)]).result(1).clone()
}

/// The signature chosen at a place and the number of its parameter there.
fn help(needle: &str) -> Option<(String, i64)> {
    chosen(&ask("textDocument/signatureHelp", vec![("position", at(MAIN, needle))]))
}

fn chosen(help: &Value) -> Option<(String, i64)> {
    let active = usize::try_from(help.get("activeSignature")?.as_i64()?).expect("a position");
    let label = string(&help.get("signatures")?.as_array()?[active], "label");
    Some((label, help.get("activeParameter")?.as_i64()?))
}

#[test]
fn a_call_shows_its_parameters_and_the_one_under_the_cursor() {
    let pad = "pad(text: string, width: number, ...marks: string[]): string".to_owned();
    assert_eq!(help("\"a\", 3"), Some((pad.clone(), 0)));
    assert_eq!(help("3, \"x\""), Some((pad.clone(), 1)));
    assert_eq!(help("\"y\")"), Some((pad.clone(), 2)));
    assert_eq!(help("4);"), Some(("new Box(side: number): Box".to_owned(), 0)));
    // Inside the brackets of a call that is an argument, the help is that of the inner one.
    assert_eq!(help("), width"), Some(("named2(): string".to_owned(), 0)));
    assert_eq!(help("export {"), None);
}

#[test]
fn a_comma_of_a_comment_is_not_between_two_arguments() {
    let text = MAIN.replace("(\"a\", 3,", "(\"a\" /* one, two */, 3 // a, b\n,");
    let project = Project::new(&[("src/main.ts", &text)]);
    let parameter = |needle: &str| {
        let params = object([("textDocument", project.document("src/main.ts")), ("position", at(&text, needle))]);
        let session = project.session(&[("src/main.ts", &text)], &[("textDocument/signatureHelp", params)]);
        chosen(session.result(1)).expect("a signature").1
    };
    assert_eq!([", 3 //", "3 //", "\n, \"x\"", "\"x\""].map(parameter), [0, 1, 1, 2]);
}

#[test]
fn hints_say_the_types_and_the_parameters_that_the_text_does_not() {
    let whole = over(MAIN, MAIN);
    let hints = ask("textDocument/inlayHint", vec![("range", whole)]);
    let line = |hint: &Value| hint.get("position").and_then(|p| p.get("line")).and_then(Value::as_i64).expect("a line");
    let got: Vec<_> = hints.as_array().expect("a list").iter().map(|h| (line(h) + 1, string(h, "label"))).collect();
    let want = [
        (2, "separator:"),
        (10, ": number"),
        (10, "text:"),
        (10, "width:"),
        (11, "side:"),
        (12, ": number[]"),
        (12, ": number"),
    ];
    assert_eq!(got, want.map(|(line, label)| (line, label.to_owned())));
}
