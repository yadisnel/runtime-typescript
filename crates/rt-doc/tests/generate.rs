//! The documentation of a package with everything that a comment may have.

use std::path::Path;

use rt_doc::examples::examples;
use rt_doc::package::{Item, Package};
use rt_doc::{html, json, llms};
use rt_project::project::Project;

fn package(is_private: bool) -> Package {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/shapes");
    Package::of(&Project::find(&folder, None).expect("the project of the fixture"), is_private)
}

fn item<'p>(package: &'p Package, module: &str, name: &str) -> &'p Item {
    let module = package.modules.iter().find(|one| one.name == module).expect("the module");
    module.items.iter().find(|item| item.name == name).expect("the item")
}

fn page(package: &Package, name: &str) -> String {
    html::pages(package).into_iter().find(|(file, _)| file == name).expect("the page").1
}

#[test]
fn every_export_has_an_entry_and_nothing_else_has() {
    let package = package(false);
    let names: Vec<(&str, Vec<&str>)> = package
        .modules
        .iter()
        .map(|module| (module.name.as_str(), module.items.iter().map(|item| item.name.as_str()).collect()))
        .collect();
    let first = vec!["metres", "join", "Rectangle", "area", "unit", "Total", "Square"];
    let values = vec!["reader", "part", "ruler", "lengths", "Length", "Listed"];
    assert_eq!(names, [("shapes", first), ("shapes/units", vec!["Metres", "metres"]), ("shapes/values", values)]);
    assert_eq!(package.modules[0].text, "The shapes and their areas. Each area is in square metres.");
    let members: Vec<&str> = item(&package, "shapes", "Total").members.iter().map(Item::own_name).collect();
    assert_eq!(members, ["add", "value"]);
}

#[test]
fn a_private_name_is_there_only_when_it_is_asked_for() {
    let has = |package: &Package| package.modules[0].items.iter().any(|item| item.name == "hidden");
    assert!(!has(&package(false)) && has(&package(true)));
}

#[test]
fn what_is_internal_is_there_only_when_it_is_asked_for() {
    let has = |is_private: bool| {
        let package = package(is_private);
        let has_item = package.modules[0].items.iter().any(|item| item.name == "ofTheProject");
        (has_item, package.modules.iter().any(|module| module.name == "shapes/own"))
    };
    assert_eq!((has(false), has(true)), ((false, false), (true, true)));
}

#[test]
fn what_a_module_takes_from_another_points_to_it() {
    let package = package(false);
    assert_eq!(item(&package, "shapes", "metres").from.as_deref(), Some("shapes/units"));
    assert_eq!(item(&package, "shapes", "join").from.as_deref(), Some("rt:path"));
    assert_eq!(item(&package, "shapes/units", "metres").from, None);
}

#[test]
fn a_type_that_is_not_written_is_the_one_of_the_checker() {
    assert_eq!(item(&package(false), "shapes", "unit").signature, "const unit: 1");
}

#[test]
fn what_a_comment_lacks_is_told_with_its_place() {
    let wanted = [
        "src/mod.ts:33: the comment of `area` has a tag that TSDoc does not have: `@wrong`",
        "src/mod.ts:40: `unit` has no documentation",
    ];
    assert_eq!(package(false).warnings, wanted);
}

#[test]
fn a_page_links_the_types_and_shows_what_the_comment_says() {
    let page = page(&package(false), "shapes.html");
    for wanted in [
        "<section class=\"item\" id=\"area\">",
        "<a href=\"shapes.html#Rectangle\">Rectangle</a>",
        "<a href=\"shapes-units.html#Metres\"><code>Metres</code></a>",
        "<strong>zero</strong>",
        "<code>&lt;b&gt;</code>",
        "<dt><code>shape</code></dt><dd><p>the shape to measure</p>",
        "<a href=\"shapes-units.html#metres\">shapes/units</a>",
        "const size = area({ width: 2, height: 3 });",
        "<section class=\"member\" id=\"Total.add\">",
    ] {
        assert!(page.contains(wanted), "{wanted} is not in\n{page}");
    }
}

#[test]
fn the_pages_are_whole_without_a_script_and_the_search_has_every_name() {
    let package = package(false);
    let names: Vec<String> = html::pages(&package).into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        names,
        ["index.html", "style.css", "search.js", "shapes.html", "shapes-units.html", "shapes-values.html"]
    );
    assert!(page(&package, "index.html").contains("Areas of <code>flat</code> shapes."));
    let search = page(&package, "search.js");
    assert!(search.contains(r#"["Total.add","method","shapes.html#Total.add","Adds an area."]"#), "{search}");
    assert!(search.contains(r#""Reads a length, as metres(\"2 m\")."]"#), "{search}");
    let units = page(&package, "shapes-units.html");
    assert!(units.contains("</small><div><p>Reads a length, as <code>metres("), "{units}");
}

#[test]
fn the_json_has_what_the_pages_have() {
    let whole = json::json(&package(false));
    let value = rt_json_core::parse(whole.as_bytes()).expect("JSON");
    let modules = value.get("modules").and_then(|all| all.as_array()).expect("the modules");
    let items = modules[0].get("items").and_then(|all| all.as_array()).expect("the items");
    let area = items.iter().find(|item| item.get("name").and_then(|name| name.as_str()) == Some("area"));
    let throws = area.and_then(|area| area.get("throws")?.as_array()?.first()).expect("what it throws");
    assert_eq!(throws.get("type").and_then(|class| class.as_str()), Some("RangeError"));
}

#[test]
fn an_agent_gets_an_index_and_every_symbol_with_an_example() {
    let package = package(false);
    let line = "- [shapes](llms-full.txt#shapes): The shapes and their areas.\n";
    let index = llms::index(&package);
    assert!(
        index.starts_with("# shapes\n\n> Areas of `flat` shapes.\n\n## Modules\n\n") && index.contains(line),
        "{index}"
    );
    let full = llms::full(&package);
    for wanted in [
        "### area\n",
        "### Metres\n",
        "The area of a shape. It rounds nothing.\n\n```ts\nconst size",
        ": Adds an area.\n",
        "The example of `area` shows it.\n",
    ] {
        assert!(full.contains(wanted), "{wanted} is not in\n{full}");
    }
}

#[test]
fn a_symbol_has_the_members_of_what_nothing_can_import() {
    let package = package(false);
    let square = item(&package, "shapes", "Square");
    let names: Vec<&str> = square.members.iter().map(Item::own_name).collect();
    assert_eq!(names, ["side", "name", "unit"]);
    assert_eq!(square.members[1].comment.text, "What it is called.");
}

/// The members of a symbol, as they are written.
fn members(package: &Package, module: &str, name: &str) -> Vec<String> {
    item(package, module, name).members.iter().map(|member| member.signature.clone()).collect()
}

#[test]
fn a_value_has_the_functions_that_are_put_in_it() {
    let package = package(false);
    let reader = item(&package, "shapes/values", "reader");
    assert_eq!(
        reader.signature,
        "const reader = class {
  static read(text: string): number;
}"
    );
    assert_eq!(reader.members[0].comment.text, "The length that a text has.");
    let part = members(&package, "shapes/values", "part");
    assert_eq!(part, ["MOST: number", "of(values: number[], at: number): number"]);
    assert_eq!(item(&package, "shapes/values", "part").members[0].comment.text, "The highest one.");
}

#[test]
fn a_value_has_the_members_of_its_class_when_nothing_can_import_it() {
    let package = package(false);
    let ruler = item(&package, "shapes/values", "ruler");
    assert_eq!(ruler.signature, "const ruler: Ruler");
    assert_eq!(members(&package, "shapes/values", "ruler"), ["reaches(length: number): boolean"]);
}

#[test]
fn a_type_and_a_value_with_its_name_are_one_symbol() {
    let package = package(false);
    let length = item(&package, "shapes/values", "Length");
    let signature = "type Length = number | undefined
const Length = class {
  static none(): Length;
}";
    assert_eq!((length.signature.as_str(), length.kind()), (signature, Some("const")));
    assert_eq!((length.comment.text.as_str(), length.comment.examples.len()), ("A length, or nothing.", 1));
}

#[test]
fn a_class_has_the_members_of_the_classes_of_other_files_that_nothing_can_import() {
    let listed = members(&package(false), "shapes/values", "Listed");
    assert_eq!(
        listed,
        [
            "static of(first: string): Listed",
            "*[Symbol.iterator](): Generator<string>",
            "readonly first: string",
            "clear(): void",
            "get size(): number"
        ]
    );
}

#[test]
fn a_member_named_with_a_symbol_has_its_whole_name() {
    let package = package(false);
    let each = &item(&package, "shapes/values", "Listed").members[1];
    assert_eq!((each.name.as_str(), each.own_name()), ("Listed.[Symbol.iterator]", "[Symbol.iterator]"));
    assert_eq!(each.comment.text, "Gives each one.");
}

#[test]
fn an_object_has_what_it_is_written_with() {
    let package = package(false);
    assert_eq!(
        members(&package, "shapes/values", "lengths"),
        [
            "half(length: number): number",
            "MOST: number",
            "double(length: number): number",
            "third(length: number): number"
        ]
    );
    let lengths = item(&package, "shapes/values", "lengths");
    let said: Vec<&str> = lengths.members.iter().map(|member| member.comment.text.as_str()).collect();
    assert_eq!(said, ["Half of a length.", "", "Twice a length.", ""]);
}

#[test]
fn each_example_is_a_program_that_imports_its_module() {
    let all = examples(&package(false), &|module| Some(format!("../../{}", module.path)));
    assert_eq!(all.len(), 2);
    assert_eq!((all[0].path.as_str(), all[0].programs.len()), ("src/mod.ts", 1));
    let program = &all[0].programs[0].code;
    assert!(program.contains("import { area } from \"../../src/mod.ts\";\n"), "{program}");
    assert!(program.contains("(\"example of area\", async () => {\nconst size = area("), "{program}");
    let of_all = &examples(&package(false), &|_| None)[0].programs[0].code;
    assert!(!of_all.contains("import { area }"), "{of_all}");
}
