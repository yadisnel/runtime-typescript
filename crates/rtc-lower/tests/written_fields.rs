//! The optional fields that the program assigns: an object gets a place for one when the assignment may reach it.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::printer::print;
use rtc_lower::{Options, lower};
use rtc_types::{File, check};

/// A class and an interface that its objects fit: all the fields of the interface are optional, and they share one.
const TYPES: &str = "class Held { items = 1; more = 2 }
interface Meta { items?: number; title?: string; template?: string }
function size(held: Held): number { return held.items + held.more; }
";

/// The shape of `Held` in the program with `text`, whose `run` makes one.
fn held(text: &str) -> String {
    let text = format!("{TYPES}{text}");
    let inputs = [File { name: "main.ts", text: &text }];
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let options = rtc_analysis::Options { handlers: vec![(0, "run".to_owned())], ..Default::default() };
    let lowered = lower(analyze(&checked.program, &options, &Here), &inputs, Options::default());
    assert_eq!(lowered.unsupported, []);
    let text = print(&lowered.program.modules[0]);
    let shape = text.lines().find(|line| line.starts_with("shape ") && line.contains("items: "));
    shape.and_then(|line| line.split_once('{')).expect("the shape of the class").1.to_owned()
}

#[test]
fn a_class_gets_no_field_of_a_literal_that_the_function_makes() {
    let none = held("export function run(): string { return `${size(new Held())}`; }\n");
    let merged = held(
        "function merged(outer: Meta, own: Meta): Meta {
  const all: Meta = { ...outer, ...own };
  if (own.title !== undefined) { all.title = `${own.title}!`; }
  if (own.template !== undefined) { all.template = own.template; }
  return all;
}
export function run(): string { return `${size(new Held())}${merged({ title: \"a\" }, {}).title}`; }\n",
    );
    assert_eq!(merged, none);
}

#[test]
fn a_class_gets_the_field_that_an_assignment_may_give_it() {
    let given = [
        "function named(meta: Meta): void { meta.title = \"a\"; }",
        "function named(meta: Meta): void { let one: Meta = {}; one = meta; one.title = \"a\"; }",
        "function named(meta: Meta): void { const one = meta; one.title = \"a\"; }",
    ];
    for named in given {
        let run = "export function run(): string { const h = new Held(); named(h); return `${size(h)}`; }";
        let shape = held(&format!("{named}\n{run}\n"));
        assert!(shape.contains("title: "), "{named}: {shape}");
        assert!(!shape.contains("template: "), "{named}: {shape}");
    }
}
