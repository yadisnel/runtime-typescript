//! The colour of each name (064 FR-001).

use crate::support::Project;
use rt_json_core::Value;
use rt_lsp::handlers::tokens::{MODIFIERS, TYPES};
use rt_lsp::message::object;

const MAIN: &str = "import { area, type Shape } from \"./shapes\";\nimport * as shapes from \"./shapes\";\nconst tile: Shape = { size: 1 };\nexport const é = \"😀\" + area(tile);\nlet last = shapes.area(tile);\nlast = tile.size;\n";
const SHAPES: &str = "export interface Shape {\n  size: number;\n}\nexport function area(shape: Shape): number {\n  return shape.size;\n}\n";

/// The text of each token, with its kind and its modifiers.
fn shown(data: &[Value], text: &str) -> Vec<String> {
    let lines: Vec<Vec<u16>> = text.lines().map(|line| line.encode_utf16().collect()).collect();
    let (mut line, mut character) = (0, 0);
    let mut out = Vec::new();
    for token in data.chunks(5) {
        let number = |at: usize| usize::try_from(token[at].as_i64().expect("a number")).expect("from 0");
        character = if number(0) == 0 { character + number(1) } else { number(1) };
        line += number(0);
        let name = String::from_utf16(&lines[line][character..character + number(2)]).expect("a name");
        let modifiers = (0..MODIFIERS.len()).filter(|bit| number(4) >> bit & 1 == 1).map(|bit| MODIFIERS[bit]);
        out.push([vec![name.as_str(), TYPES[number(3)]], modifiers.collect()].concat().join(" "));
    }
    out
}

#[test]
fn each_name_has_the_kind_of_what_it_names() {
    let project = Project::new(&[("src/main.ts", MAIN), ("src/shapes.ts", SHAPES)]);
    let params = object([("textDocument", project.document("src/main.ts"))]);
    let session = project.session(&[("src/main.ts", MAIN)], &[("textDocument/semanticTokens/full", params)]);
    let data = session.result(1).get("data").and_then(Value::as_array).expect("the tokens");
    let want = [
        "area function",
        "Shape interface",
        "shapes namespace declaration",
        "tile variable declaration readonly",
        "Shape interface",
        "size property",
        "é variable declaration readonly",
        "area function",
        "tile variable readonly",
        "last variable declaration",
        "shapes namespace",
        "area function",
        "tile variable readonly",
        "last variable",
        "tile variable readonly",
        "size property",
    ];
    assert_eq!(shown(data, MAIN), want);
}
