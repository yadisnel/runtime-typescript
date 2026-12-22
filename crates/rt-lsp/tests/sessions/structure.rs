//! What a module declares and how its text folds and is selected (064 FR-001).

use crate::support::{Project, at, string, under};
use rt_json_core::Value;
use rt_lsp::message::object;

const MAIN: &str = "/*\n * The shapes.\n */\nimport { join } from \"./text\";\nimport { split } from \"./text\";\n\nexport class Box {\n  size = 1;\n  grow(by: number): void {\n    const next = this.size + by;\n    this.size = next;\n  }\n}\n\nexport interface Named {\n  name: string;\n}\n\nexport const total = join([\n  \"a\",\n]) + split(\"b\");\n";
const TEXT: &str = "export function join(parts: string[]): string {\n  return parts.join(\"\");\n}\nexport function split(text: string): string {\n  return text;\n}\n";

fn project() -> Project {
    Project::new(&[("src/main.ts", MAIN), ("src/text.ts", TEXT)])
}

fn one(project: &Project, method: &str, more: Option<(&'static str, Value)>) -> Value {
    let params = object([("textDocument", project.document("src/main.ts"))].into_iter().chain(more));
    project.session(&[("src/main.ts", MAIN)], &[(method, params)]).result(1).clone()
}

/// The names of some symbols, with those inside each one.
fn names(symbols: &Value) -> Vec<String> {
    let one = |symbol: &Value| {
        let inside = names(symbol.get("children").expect("children"));
        let name = string(symbol, "name");
        if inside.is_empty() { name } else { format!("{name}({})", inside.join(" ")) }
    };
    symbols.as_array().expect("a list").iter().map(one).collect()
}

#[test]
fn a_module_gives_what_it_declares_and_not_the_names_inside_its_functions() {
    let project = project();
    let symbols = one(&project, "textDocument/documentSymbol", None);
    assert_eq!(names(&symbols), ["Box(size grow)", "Named(name)", "total"]);
    let first = &symbols.as_array().expect("a list")[0];
    assert!(under(MAIN, first.get("range").expect("a range")).starts_with("export class Box {"));
    assert_eq!(under(MAIN, first.get("selectionRange").expect("a range")), "Box");
}

#[test]
fn the_project_gives_the_names_that_fit_a_query() {
    let project = project();
    let params = object([("query", "SP".into())]);
    let session = project.session(&[("src/main.ts", MAIN)], &[("workspace/symbol", params)]);
    let found = session.result(1).as_array().expect("a list");
    assert_eq!(found.iter().map(|symbol| string(symbol, "name")).collect::<Vec<_>>(), ["split"]);
    assert_eq!(string(found[0].get("location").expect("a place"), "uri"), project.uri("src/text.ts"));
}

#[test]
fn bodies_imports_comments_and_long_literals_fold() {
    let folds = one(&project(), "textDocument/foldingRange", None);
    let line = |fold: &Value, name: &str| fold.get(name).and_then(Value::as_i64).expect("a line") + 1;
    let kind = |fold: &Value| fold.get("kind").and_then(Value::as_str).unwrap_or("").to_owned();
    let all = folds.as_array().expect("a list").iter();
    let mut got: Vec<_> = all.map(|fold| (line(fold, "startLine"), line(fold, "endLine"), kind(fold))).collect();
    got.sort();
    let want = [(1, 3, "comment"), (4, 5, "imports"), (7, 12, ""), (9, 11, ""), (15, 16, ""), (19, 20, "")];
    assert_eq!(got, want.map(|(first, last, kind)| (first, last, kind.to_owned())));
}

#[test]
fn a_selection_grows_from_the_name_to_the_module() {
    let positions = Value::Array(vec![at(MAIN, "by;")]);
    let found = one(&project(), "textDocument/selectionRange", Some(("positions", positions)));
    let mut next = Some(&found.as_array().expect("a list")[0]);
    let mut texts = Vec::new();
    while let Some(selection) = next {
        texts.push(under(MAIN, selection.get("range").expect("a range")));
        next = selection.get("parent");
    }
    assert_eq!(&texts[..3], ["by", "this.size + by", "const next = this.size + by;"]);
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("grow(by") && text.ends_with("}\n  }") || text.ends_with("next;\n  }"))
    );
    assert!(texts.windows(2).all(|pair| pair[0].len() < pair[1].len()));
    assert!(texts.last().expect("the module").contains("export const total"));
}
