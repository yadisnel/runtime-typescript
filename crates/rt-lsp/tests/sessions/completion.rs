//! What fits where the cursor is (064 FR-001, FR-003).

use rt_json_core::Value;
use rt_lsp::message::object;

use crate::support::{Project, at, edited, string};

const SHAPES: &str = "export interface Shape {\n  size: number;\n  name?: string;\n}\nexport function area(shape: Shape): number {\n  return shape.size;\n}\n";

/// The names that fit where a text has `|`, and the document without it.
fn ask(marked: &str) -> (String, Vec<Value>) {
    let text = marked.replace('|', "");
    let project = Project::new(&[
        ("src/main.ts", "export const saved = 1;\n"),
        ("src/shapes.ts", SHAPES),
        ("src/lib/lone.ts", "export const alone = 1;\n"),
    ]);
    let position = at(marked, "|");
    let params = object([("textDocument", project.document("src/main.ts")), ("position", position)]);
    let session = project.session(&[("src/main.ts", &text)], &[("textDocument/completion", params)]);
    let found = session.result(1).as_array().expect("a list").to_vec();
    (text, found)
}

fn names(marked: &str) -> Vec<String> {
    ask(marked).1.iter().map(|item| string(item, "label")).collect()
}

#[test]
fn a_dot_gives_the_members_of_the_value_before_it() {
    let shape = "import type { Shape } from \"./shapes\";\nconst tile: Shape = { size: 1 };\n";
    assert_eq!(names(&format!("{shape}tile.|\nexport {{ tile }};\n")), ["name", "size"]);
    assert_eq!(names(&format!("{shape}export const n = tile.si|ze;\n")), ["name", "size"]);
    let list = names("const list = [1, 2];\nexport const first = list.|;\n");
    assert!(["at", "join", "length", "map"].iter().all(|name| list.iter().any(|one| one == name)), "{list:?}");
    assert!(!list.iter().any(|one| one == "trim"), "{list:?}");
    let text = names("const word = \"a\";\nexport const first = word.|;\n");
    assert!(["length", "trim"].iter().all(|name| text.iter().any(|one| one == name)), "{text:?}");
    assert_eq!(names("import * as shapes from \"./shapes\";\nshapes.|\nexport {};\n"), ["Shape", "area"]);
}

#[test]
fn a_name_gives_those_of_its_scope_and_those_that_an_import_brings() {
    let found = names(
        "const outer = 1;\nexport function f(given: number): number {\n  const inner = 2;\n  return |;\n}\nfunction g(): void {\n  const hidden = 1;\n}\n",
    );
    assert!(
        ["outer", "f", "given", "inner", "g", "area", "alone"].iter().all(|n| found.iter().any(|f| f == n)),
        "{found:?}"
    );
    assert!(!found.iter().any(|name| name == "hidden" || name.starts_with("rt__")), "{found:?}");
}

/// The text after choosing a name, without the name itself.
fn brought(marked: &str, name: &str) -> String {
    let (text, found) = ask(marked);
    let item = found.iter().find(|item| string(item, "label") == name).expect("the name");
    edited(&text, item.get("additionalTextEdits").and_then(Value::as_array).expect("an import"))
}

#[test]
fn a_name_of_another_file_comes_with_its_import() {
    assert_eq!(brought("export const a = |;\n", "area"), "import { area } from \"./shapes\";\n\nexport const a = ;\n");
    assert_eq!(
        brought("import { area } from \"./shapes\";\n\nexport const a: Sh| = area;\n", "Shape"),
        "import { area, type Shape } from \"./shapes\";\n\nexport const a: Sh = area;\n"
    );
    assert_eq!(
        brought("import { area } from \"./shapes\";\n\nexport const a = area(|);\n", "alone"),
        "import { area } from \"./shapes\";\nimport { alone } from \"./lib/lone\";\n\nexport const a = area();\n"
    );
}

#[test]
fn an_object_gives_the_keys_it_lacks_and_a_text_gives_nothing() {
    let found = names("import type { Shape } from \"./shapes\";\nexport const tile: Shape = { size: 1, | };\n");
    assert!(found.iter().any(|name| name == "name") && !found.iter().any(|name| name == "size"), "{found:?}");
    assert_eq!(names("export const a = \"x |\";\n"), Vec::<String>::new());
    assert_eq!(names("// a |\nexport const a = 1;\n"), Vec::<String>::new());
}
