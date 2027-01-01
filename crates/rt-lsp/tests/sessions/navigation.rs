//! Definitions, references and renames across the modules of a project.

use crate::support::{Project, Session, at, edited, edits, string, under};
use rt_json_core::Value;
use rt_lsp::message::object;

const SHAPES: &str = "/** Something with a size. */\nexport interface Shape {\n  size: number;\n  name?: string;\n}\n\nexport class Square implements Shape {\n  #side: number;\n  constructor(side: number) {\n    this.#side = side;\n  }\n  get size(): number {\n    return this.#side * this.#side;\n  }\n}\n\nexport enum Level {\n  Low = 1,\n  High = 2,\n}\n\nexport function area(shape: Shape): number {\n  const { size } = shape;\n  return size;\n}\n";
const MAIN: &str = "import { area as measure, Level, type Shape, Square } from \"./shapes\";\nimport * as shapes from \"./shapes\";\n\nconst tile: Shape = { size: 2, name: \"tile\" };\nconst size = 3;\nconst other: Shape = { size };\nconst square = new Square(size);\nexport const total = measure(tile) + shapes.area(other) + square.size + tile.size;\nexport const level = Level.High;\n";

fn project() -> Project {
    Project::new(&[("src/main.ts", MAIN), ("src/shapes.ts", SHAPES)])
}

/// The parameters of a request at `offset` bytes after the first `needle`.
fn place(project: &Project, (path, text): (&str, &str), needle: &str) -> Value {
    object([("textDocument", project.document(path)), ("position", at(text, needle))])
}

fn ask(project: &Project, method: &'static str, params: Vec<Value>) -> Session {
    let requests: Vec<(&str, Value)> = params.into_iter().map(|params| (method, params)).collect();
    project.session(&[("src/main.ts", MAIN), ("src/shapes.ts", SHAPES)], &requests)
}

/// The places of a result: the name of the file, the line from 1, and the text there.
fn places(project: &Project, result: &Value) -> Vec<(&'static str, i64, String)> {
    let one = |location: &Value| {
        let (name, text) = [("main", MAIN), ("shapes", SHAPES)]
            .into_iter()
            .find(|(name, _)| string(location, "uri") == project.uri(&format!("src/{name}.ts")))
            .expect("a file of the project");
        let range = location.get("range").expect("a range");
        let line = range.get("start").and_then(|s| s.get("line")).and_then(Value::as_i64).expect("a line");
        (name, line + 1, under(text, range))
    };
    match result {
        Value::Null => Vec::new(),
        Value::Array(all) => all.iter().map(one).collect(),
        one_place => vec![one(one_place)],
    }
}

fn place_of(file: &'static str, line: i64, text: &str) -> (&'static str, i64, String) {
    (file, line, text.to_owned())
}

#[test]
fn a_name_leads_to_its_declaration_in_another_module() {
    let project = project();
    let (main, shapes) = (("src/main.ts", MAIN), ("src/shapes.ts", SHAPES));
    let asked = vec![
        place(&project, main, "measure(tile)"),
        place(&project, main, "area(other)"),
        place(&project, main, "size + tile"),
        place(&project, main, "High"),
        place(&project, main, "size: 2"),
        place(&project, shapes, "side * this"),
        place(&project, main, "tile) +"),
        place(&project, main, " 3;"),
        place(&project, main, "\"./shapes\""),
    ];
    let session = ask(&project, "textDocument/definition", asked);
    let got: Vec<_> = (1..=9).map(|id| places(&project, session.result(id))).collect();
    let want = vec![
        vec![place_of("shapes", 22, "area")],
        vec![place_of("shapes", 22, "area")],
        vec![place_of("shapes", 12, "size")],
        vec![place_of("shapes", 19, "High")],
        vec![place_of("shapes", 3, "size")],
        vec![place_of("shapes", 8, "side")],
        vec![place_of("main", 4, "tile")],
        vec![],
        vec![place_of("shapes", 1, "")],
    ];
    assert_eq!(got, want);
}

#[test]
fn a_value_leads_to_the_declaration_of_its_type_and_a_member_to_those_that_give_it() {
    let project = project();
    let main = ("src/main.ts", MAIN);
    let asked = vec![place(&project, main, "tile) +"), place(&project, main, "square.size")];
    let session = ask(&project, "textDocument/typeDefinition", asked);
    assert_eq!(places(&project, session.result(1)), vec![place_of("shapes", 2, "Shape")]);
    assert_eq!(places(&project, session.result(2)), vec![place_of("shapes", 7, "Square")]);
    let asked = vec![place(&project, ("src/shapes.ts", SHAPES), "size: number"), place(&project, main, "Shape,")];
    let session = ask(&project, "textDocument/implementation", asked);
    assert_eq!(places(&project, session.result(1)), vec![place_of("shapes", 12, "size")]);
    assert_eq!(places(&project, session.result(2)), vec![place_of("shapes", 7, "Square")]);
}

#[test]
fn the_references_of_a_member_are_those_of_every_module() {
    let project = project();
    let with = |params: Value, declaration: bool| {
        let Value::Object(mut params) = params else { panic!("an object") };
        params.insert("context", object([("includeDeclaration", Value::from(declaration))]));
        Value::Object(params)
    };
    let member = place(&project, ("src/shapes.ts", SHAPES), "size: number");
    let local = place(&project, ("src/main.ts", MAIN), "size = 3");
    let session = ask(&project, "textDocument/references", vec![with(member, false), with(local, true)]);
    let mut got = places(&project, session.result(1));
    got.sort();
    let main = [4, 6, 8, 8].map(|line| place_of("main", line, "size"));
    assert_eq!(got, main.into_iter().chain([place_of("shapes", 23, "size")]).collect::<Vec<_>>());
    let got = places(&project, session.result(2));
    assert_eq!(got, [5, 6, 7].map(|line| place_of("main", line, "size")).to_vec());
}

/// The two files after a rename.
fn renamed(project: &Project, session: &Session, id: i64) -> (String, String) {
    let edit = session.result(id);
    let file = |path: &str, text: &str| edited(text, edits(edit, &project.uri(path)));
    (file("src/main.ts", MAIN), file("src/shapes.ts", SHAPES))
}

fn to(params: Value, name: &str) -> Value {
    let Value::Object(mut params) = params else { panic!("an object") };
    params.insert("newName", Value::from(name));
    Value::Object(params)
}

#[test]
fn a_rename_reaches_every_module_and_keeps_what_the_program_does() {
    let project = project();
    let (main, shapes) = (("src/main.ts", MAIN), ("src/shapes.ts", SHAPES));
    let asked = vec![
        to(place(&project, main, "size + tile"), "extent"),
        to(place(&project, main, "size = 3"), "edge"),
        to(place(&project, shapes, "area"), "surface"),
        to(place(&project, shapes, "side: number;"), "length"),
        to(place(&project, main, "measure,"), "weigh"),
    ];
    let session = ask(&project, "textDocument/rename", asked);
    let (new_main, new_shapes) = renamed(&project, &session, 1);
    assert_eq!(
        new_main,
        MAIN.replace("size: 2", "extent: 2").replace("{ size }", "{ extent: size }").replace(".size", ".extent")
    );
    assert_eq!(
        new_shapes,
        SHAPES
            .replace("  size: number", "  extent: number")
            .replace("get size", "get extent")
            .replace("{ size }", "{ extent: size }")
    );
    let (new_main, new_shapes) = renamed(&project, &session, 2);
    assert_eq!(
        new_main,
        MAIN.replace("size = 3", "edge = 3")
            .replace("{ size }", "{ size: edge }")
            .replace("Square(size)", "Square(edge)")
    );
    assert_eq!(new_shapes, SHAPES);
    let (new_main, new_shapes) = renamed(&project, &session, 3);
    assert_eq!(new_main, MAIN.replace("area", "surface"));
    assert_eq!(new_shapes, SHAPES.replace("area", "surface"));
    let (_, new_shapes) = renamed(&project, &session, 4);
    assert_eq!(new_shapes, SHAPES.replace("#side", "#length"));
    let (new_main, new_shapes) = renamed(&project, &session, 5);
    assert_eq!((new_main, new_shapes), (MAIN.replace("measure", "weigh"), SHAPES.to_owned()));
}

const CARD: &str =
    "interface Props {\n  title: string;\n}\nexport function Card(props: Props): string {\n  return props.title;\n}\n";
const VIEW: &str = "import { Card } from \"./card\";\n\nexport const view = <Card title=\"a\" />;\n";

#[test]
fn a_rename_of_a_prop_reaches_the_tags_of_its_component() {
    let project = Project::new(&[("src/main.tsx", VIEW), ("src/card.tsx", CARD)]);
    let (card, view) = (("src/card.tsx", CARD), ("src/main.tsx", VIEW));
    let asked = [to(place(&project, card, "title: string"), "name"), to(place(&project, view, "title="), "name")];
    let requests = asked.map(|params| ("textDocument/rename", params));
    let session = project.session(&[view, card], &requests);
    for id in [1, 2] {
        let edit = session.result(id);
        assert_eq!(edited(VIEW, edits(edit, &project.uri(view.0))), VIEW.replace("title", "name"));
        assert_eq!(edited(CARD, edits(edit, &project.uri(card.0))), CARD.replace("title", "name"));
    }
}

/// Two interfaces with the same member, which the types of the checker do not tell apart. `@` is the member of `Pet`.
const TWINS: &str = r#"export interface Author {
  name: string;
}
export interface Pet {
  @: string;
}
interface Home {
  pet: Pet;
  list(): readonly Pet[];
}
class Shelter {
  constructor(readonly best: Pet) {}
  get last(): Pet | null {
    return this.best;
  }
}
const author: Author = { name: "a" };
const pets: Pet[] = [{ @: "b" }];
function make(): Pet {
  return { @: "c" };
}
async function late(): Promise<Pet> {
  return { @: "d" };
}
const call = (pet: Pet): string => pet.@;
function open({ @: text }: Pet, { pet }: Home): string {
  return text + pet.@;
}
function told(one: Author): string {
  return one.name;
}
export async function all(home: Home, shelter: Shelter): Promise<string[]> {
  const { @: made } = make();
  const waited = await late();
  const out = [author.name, told({ name: "e" }), made, waited.@, call({ @: "f" }), open(make(), home)];
  for (const one of pets) out.push(one.@);
  out.push(home.pet.@, shelter.best.@, shelter.last?.@ ?? "", make().@);
  return out.concat(pets.map((one) => one.@), home.list().map((one) => one.@));
}
"#;

#[test]
fn a_rename_tells_apart_two_interfaces_with_the_same_members() {
    let text = TWINS.replace('@', "name");
    let project = Project::new(&[("src/main.ts", &text)]);
    let main = ("src/main.ts", text.as_str());
    let asked = [
        to(place(&project, main, "name: string;\n}\ninterface"), "label"),
        to(place(&project, main, "name: string;\n}\nexport"), "label"),
    ];
    let requests: Vec<_> = asked.into_iter().map(|params| ("textDocument/rename", params)).collect();
    let session = project.session(&[main], &requests);
    let after = |id| edited(&text, edits(session.result(id), &project.uri(main.0)));
    assert_eq!(after(1), TWINS.replace('@', "label"));
    assert_eq!(after(2), TWINS.replace("name", "label").replace('@', "name"));
}

const LAZY: &str = "export async function load(): Promise<number> {\n  const late = await import(\"./late\");\n  return late.size;\n}\nexport type Late = import(\"./late\").Size;\n";
const LATE: &str = "export const size = 1;\nexport type Size = number;\n";

#[test]
fn the_path_of_an_import_in_an_expression_or_in_a_type_leads_to_its_module() {
    let project = Project::new(&[("src/main.ts", LAZY), ("src/late.ts", LATE)]);
    let main = ("src/main.ts", LAZY);
    let asked =
        [place(&project, main, "/late\");\n"), place(&project, main, "/late\").Size"), place(&project, main, "Size;")];
    let session = project.session(&[main], &asked.map(|params| ("textDocument/definition", params)));
    let line = |id| {
        let found = session.result(id).as_array().expect("a list");
        assert_eq!(
            found.iter().map(|one| string(one, "uri")).collect::<Vec<_>>(),
            [project.uri("src/late.ts")],
            "{id}"
        );
        found[0].get("range").and_then(|r| r.get("start")?.get("line")?.as_i64())
    };
    assert_eq!([1, 2, 3].map(line), [Some(0), Some(0), Some(1)]);
}

#[test]
fn a_rename_that_breaks_the_program_is_refused() {
    let project = project();
    let main = ("src/main.ts", MAIN);
    let asked = vec![
        to(place(&project, main, "size = 3"), "tile"),
        to(place(&project, main, "size = 3"), "class"),
        to(place(&project, main, "size = 3"), "two words"),
        to(place(&project, main, " 3;"), "three"),
        to(place(&project, main, "size: 2"), "name"),
    ];
    let session = ask(&project, "textDocument/rename", asked);
    let refused: Vec<bool> = (1..=5).map(|id| session.refused(id)).collect();
    assert_eq!(refused, [true; 5]);
}

#[test]
fn a_name_says_its_type_and_its_documentation() {
    let project = project();
    let main = ("src/main.ts", MAIN);
    let asked = vec![
        place(&project, main, "tile) +"),
        place(&project, main, "Shape,"),
        place(&project, main, "size + tile"),
        place(&project, main, " 3;"),
    ];
    let session = ask(&project, "textDocument/hover", asked);
    let text = |id| session.result(id).get("contents").map(|contents| string(contents, "value"));
    assert_eq!(
        text(1).as_deref(),
        Some("```ts\nconst tile: Shape\n```\n\nIts object is on the heap: a module binding holds it.")
    );
    assert_eq!(text(2).as_deref(), Some("```ts\ninterface Shape\n```\n\nSomething with a size."));
    assert_eq!(text(3).as_deref(), Some("```ts\n(property) size: number\n```"));
    assert_eq!(text(4), None);
}

#[test]
fn a_variable_says_where_its_value_lives_and_how_a_number_is_held() {
    let text = concat!(
        "function sum(limit: number): number {\n  const box = { total: 0.5 };\n",
        "  for (let i = 0; i < 10; i += 1) {\n    box.total += i * limit;\n  }\n  return box.total;\n}\n",
        "for (const each of [1.5]) {\n  try {\n    sum(each);\n  } catch (problem) {\n    throw problem;\n  }\n}\n",
        "export const kept = { n: sum(2) };\n",
    );
    let project = Project::new(&[("src/main.ts", text)]);
    let file = ("src/main.ts", text);
    let said = |text: &str, needles: &[&str]| {
        let asked =
            needles.iter().map(|n| ("textDocument/hover", place(&project, (file.0, text), n))).collect::<Vec<_>>();
        let session = project.session(&[(file.0, text)], &asked);
        let one = |id| string(session.result(id).get("contents").unwrap_or_else(|| panic!("nothing of {id}")), "value");
        (1..).zip(needles).map(|(id, _)| one(id)).collect::<Vec<_>>()
    };
    assert_eq!(
        said(text, &["box = ", "i = 0", "limit:", "each of", "problem) {", "kept"]),
        [
            "```ts\nconst box: { total: number; }\n```\n\nIts object is on the stack: nothing outside its function holds it.",
            "```ts\nlet i: number\n```\n\nIt is held as `i64`: it counts in a loop that has a bound.",
            "```ts\n(parameter) limit: number\n```",
            "```ts\nconst each: number\n```",
            "```ts\nconst problem: unknown\n```",
            "```ts\nconst kept: { n: number; }\n```\n\nIts object is on the heap: a module binding holds it.",
        ]
    );
    let using = concat!(
        "class Held {\n  left = 1;\n  [Symbol.dispose](): void {}\n}\n",
        "for (using one = new Held(); one.left > 0; one.left--) {}\nfor (using two of [new Held()]) {\n  two.left = 2;\n}\n",
    );
    let shown: Vec<String> =
        said(using, &["one = ", "two of"]).iter().map(|s| s.lines().nth(1).unwrap_or("").to_owned()).collect();
    assert_eq!(shown, ["const one: Held", "const two: Held"]);
    let wrong = format!("{text}export const bad: string = 1;\n");
    assert_eq!(said(&wrong, &["box = "]), ["```ts\nconst box: { total: number; }\n```"], "nothing is decided yet");
}
