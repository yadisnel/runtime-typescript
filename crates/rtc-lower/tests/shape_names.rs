//! The names of the shapes in the IR: a module calls its shapes the same whatever else the program has.

use std::collections::BTreeSet;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::printer::print;
use rtc_lower::{Options, lower};
use rtc_types::{File, check};

const POINT: File<'static> = File {
    name: "point.ts",
    text: "export function point(): string {\n  const at = { x: 1, y: 2, name: \"p\" };\n  const own = { at, list: [at] };\n  \
           return `${own.list.length}${JSON.stringify(own)}`;\n}\n",
};
const TEXT: File<'static> = File {
    name: "text.ts",
    text: "export function text(): string {\n  const one = { title: \"a\", size: 1 };\n  return JSON.stringify([one]);\n}\n",
};

const BOXES: File<'static> = File {
    name: "boxes.ts",
    text: "class Base {\n  #size = 1;\n  size(): number {\n    return this.#size;\n  }\n}\n\
           class Box extends Base {\n  #size = \"b\";\n  text(): string {\n    return `${this.#size}${this.size()}`;\n  }\n}\n\
           class Held<T> {\n  constructor(readonly value: T) {}\n}\n\
           export function boxes(): string {\n  const held = { box: new Held(new Box()) };\n  \
           return held.box.value.text();\n}\n",
};
const CLASS: File<'static> = File {
    name: "class.ts",
    text: "class Title {\n  constructor(readonly text: string) {}\n}\n\
           export function title(): string {\n  return new Title(\"t\").text;\n}\n",
};

/// The IR of the module `name` in the program of `files`, whose functions run in `run`.
fn ir(name: &str, files: &[File<'_>]) -> String {
    let checked = check(files).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = files.iter().enumerate().map(|(at, file)| (at, file.name.replace(".ts", ""))).collect();
    let options = rtc_analysis::Options { handlers, ..Default::default() };
    let lowered = lower(analyze(&checked.program, &options, &Here), files, Options::default());
    assert_eq!(lowered.unsupported, []);
    print(lowered.program.modules.iter().find(|module| &*module.name == name).expect("the module"))
}

/// The names of the shapes of `text` that have no class.
fn names(text: &str) -> BTreeSet<&str> {
    let words = text.split('"').filter(|word| word.starts_with("@object."));
    words.collect()
}

#[test]
fn a_module_is_the_same_with_another_one_before_it() {
    let alone = ir("point.ts", &[POINT]);
    assert_eq!(names(&alone).len(), 2, "{alone}");
    let after = ir("point.ts", &[TEXT, POINT]);
    let before = ir("point.ts", &[POINT, TEXT]);
    assert_eq!(names(&alone), names(&after));
    assert_eq!(names(&alone), names(&before));
}

#[test]
fn the_types_of_classes_say_the_same_with_another_class_before_them() {
    let alone = ir("boxes.ts", &[BOXES]);
    let after = ir("boxes.ts", &[CLASS, BOXES]);
    assert!(names(&alone).len() >= 3, "{alone}");
    assert_eq!(names(&alone), names(&after));
}
