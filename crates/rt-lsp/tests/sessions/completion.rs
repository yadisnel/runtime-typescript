//! What fits where the cursor is.

use rt_json_core::Value;
use rt_lsp::message::object;

use crate::support::{Project, at, edited, string};

const SHAPES: &str = "export interface Shape {\n  size: number;\n  name?: string;\n}\nexport function area(shape: Shape): number {\n  return shape.size;\n}\n";

/// The names that fit where a text has `|`, and the document without it.
fn ask(marked: &str) -> (String, Vec<Value>) {
    ask_in("src/main.ts", marked)
}

fn ask_in(path: &str, marked: &str) -> (String, Vec<Value>) {
    let text = marked.replace('|', "");
    let project = Project::new(&[
        ("src/main.ts", "export const saved = 1;\n"),
        ("src/view.tsx", "export const saved = 1;\n"),
        ("src/lib/card.tsx", "export function Card(props: { title: string }): string {\n  return props.title;\n}\n"),
        ("src/shapes.ts", SHAPES),
        ("src/lib/lone.ts", "export const alone = 1;\n"),
    ]);
    let position = at(marked, "|");
    let params = object([("textDocument", project.document(path)), ("position", position)]);
    let session = project.session(&[(path, &text)], &[("textDocument/completion", params)]);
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
    assert!(!found.iter().any(|name| name == "hidden" || name.to_lowercase().starts_with("rt__")), "{found:?}");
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

const GREETING: &str = "function Greeting(props: { name: string; count?: number; children?: unknown }): string {\n  return props.name;\n}\n";

fn names_in(path: &str, marked: &str) -> Vec<String> {
    ask_in(path, marked).1.iter().map(|item| string(item, "label")).collect()
}

#[test]
fn a_tag_gives_the_components() {
    for tag in ["<|", "<Gre|", "<Gre| />"] {
        let found = names_in("src/view.tsx", &format!("{GREETING}const plain = 1;\nexport const view = {tag};\n"));
        assert_eq!(found, ["Card", "Greeting"], "{tag}");
    }
    let (text, found) = ask_in("src/view.tsx", "export const view = <Ca|;\n");
    let card = found.iter().find(|item| string(item, "label") == "Card").expect("the component");
    let edits = card.get("additionalTextEdits").and_then(Value::as_array).expect("an import");
    assert_eq!(edited(&text, edits), "import { Card } from \"./lib/card\";\n\nexport const view = <Ca;\n");
}

#[test]
fn a_tag_gives_the_props_it_lacks() {
    for (tag, expected) in [
        ("<Greeting | />", vec!["count", "name"]),
        ("<Greeting |", vec!["count", "name"]),
        ("<Greeting na|", vec!["count", "name"]),
        ("<Greeting name=\"ada\" | />", vec!["count"]),
        ("<Greeting |>text</Greeting>", vec!["count", "name"]),
        ("<Greeting name=\"a |\" />", vec![]),
        ("<Missing | />", vec![]),
    ] {
        let found = names_in("src/view.tsx", &format!("{GREETING}export const view = {tag};\n"));
        assert_eq!(found, expected, "{tag}");
    }
}

/// The manifest after choosing what fits at `|`, for each thing that does.
fn manifest(marked: &str) -> Vec<(String, String)> {
    let (text, found) = ask_in("rt.toml", marked);
    let chosen = |item: &Value| edited(&text, std::slice::from_ref(item.get("textEdit").expect("an edit")));
    found.iter().map(|item| (string(item, "label"), chosen(item))).collect()
}

fn labels(marked: &str) -> Vec<String> {
    manifest(marked).into_iter().map(|(label, _)| label).collect()
}

#[test]
fn a_manifest_gives_the_keys_that_its_table_lacks() {
    let tls = [
        "ca_account",
        "ca_account_key",
        "ca_roots",
        "cert",
        "domains",
        "email",
        "http_port",
        "key",
        "mode",
        "storage",
        "storage_key",
    ];
    assert_eq!(labels("[tls]\n|\nca = \"a\"\n"), tls);
    assert_eq!(labels("[tls]\nca = \"a\"\nmo|\n[server]\n"), tls);
    assert_eq!(labels("[database.main]\n|"), ["url"]);
    assert_eq!(labels("[redirects.x]\n|"), Vec::<String>::new());
    let build = manifest("[build]\nfonts.k| = 1\n");
    let fonts = build.iter().find(|(label, _)| label == "fonts.keep").expect("the key");
    assert_eq!(fonts.1, "[build]\nfonts.keep = 1\n");
    let root = labels("|\n[package]\nname = \"a\"\n");
    assert!(root.iter().any(|label| label == "server.port"), "{root:?}");
    assert!(!root.iter().any(|label| label.starts_with("package.") || label.contains('*')), "{root:?}");
}

#[test]
fn a_key_of_a_manifest_says_what_it_takes() {
    let detail = |marked: &str, label: &str| {
        let (_, found) = ask_in("rt.toml", marked);
        string(found.iter().find(|item| string(item, "label") == label).expect("the key"), "detail")
    };
    assert_eq!(detail("[server]\n|", "port"), "a number from 0 to 65535; 3000 by default");
    assert_eq!(detail("[server]\n|", "pin"), "true or false; true by default");
}

#[test]
fn a_manifest_gives_the_tables_it_lacks() {
    let found = manifest("[package]\nname = \"a\"\n[ser|\n");
    let server = found.iter().find(|(label, _)| label == "server").expect("the table");
    assert_eq!(server.1, "[package]\nname = \"a\"\n[server\n");
    assert!(found.iter().any(|(label, _)| label == "build.fonts"), "{found:?}");
    assert!(!found.iter().any(|(label, _)| label == "package" || label == "redirects"), "{found:?}");
    assert_eq!(manifest("[build.f|]\n").iter().find(|(l, _)| l == "build.fonts").expect("it").1, "[build.fonts]\n");
    assert_eq!(labels("[[|]]\n"), ["redirects", "rewrites"]);
}

#[test]
fn a_manifest_gives_the_values_of_a_key() {
    assert_eq!(labels("[tls]\nmode = |\n"), ["\"auto\"", "\"files\"", "\"off\""]);
    assert_eq!(manifest("[tls]\nmode = \"o|\"\n")[2].1, "[tls]\nmode = \"off\"\n");
    assert_eq!(manifest("tls.mode = \"o|\n")[2].1, "tls.mode = \"off\"\n");
    assert_eq!(labels("[server]\npin =|\n"), ["false", "true"]);
    assert_eq!(labels("[observability]\nlive = |\n"), ["false"]);
    assert_eq!(labels("[security]\nframe = |\n"), ["\"deny\"", "\"sameorigin\"", "false"]);
    for nothing in [
        "[server]\nport = |\n",
        "[tls]\n# mo|\n",
        "[tls]\nmode = \"off\" # |\n",
        "[tls]\nmode |\n",
        "[workspace]\nmembers = [\n  |\n]\n",
        "[package]\ndescription = \"\"\"\n|\n\"\"\"\n",
        "[tls] |\n",
    ] {
        assert_eq!(labels(nothing), Vec::<String>::new(), "{nothing}");
    }
}
