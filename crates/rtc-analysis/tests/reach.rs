//! Reachability: what the entry points name, call and make instances of, and nothing else.

use std::collections::BTreeSet;

use rtc_analysis::model::{FunctionKind, Model};
use rtc_analysis::reach::{Reach, Receivers, reach};
use rtc_types::ir::Program;

mod support;

use support::program;

/// The names of the functions reached, modules and constructors marked.
fn names(model: &Model<'_>, found: &Reach) -> BTreeSet<String> {
    found
        .functions
        .iter()
        .map(|id| {
            let f = &model.functions[*id];
            match f.kind {
                FunctionKind::Module => format!("module {}", f.name),
                FunctionKind::Constructor => format!("new {}", f.name),
                _ => f.name.clone(),
            }
        })
        .collect()
}

fn reached(program: &Program, receivers: Receivers) -> BTreeSet<String> {
    let model = Model::new(program);
    names(&model, &reach(&model, &[], receivers))
}

/// The same, without what the library reaches by itself.
fn reached_in_main(program: &Program, receivers: Receivers) -> BTreeSet<String> {
    let model = Model::new(program);
    let mut found = reach(&model, &[], receivers);
    let main = program.modules.iter().find(|module| module.name == "main.ts").map(|module| module.file);
    found.functions.retain(|id| Some(model.functions[*id].node.file) == main);
    names(&model, &found)
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn functions_are_reached_by_name_through_modules() {
    let program = program(&[
        (
            "lib.ts",
            "export function used(): number { return inner(); }\nfunction inner(): number { return 1; }\nexport function unused(): number { return dead(); }\nfunction dead(): number { return 2; }\nexport default function (): number { return 3; }\n",
        ),
        ("star.ts", "export function one(): number { return 1; }\nexport function two(): number { return 2; }\n"),
        ("main.ts", "import { used } from \"./lib\";\nimport * as star from \"./star\";\nshow(used(), star.one());\n"),
        ("tool.ts", "import \"./lib\";\nshow(1);\n"),
    ]);
    let expected =
        ["default", "inner", "module lib.ts", "module main.ts", "module star.ts", "module tool.ts", "one", "used"];
    assert_eq!(reached(&program, Receivers::Names), set(&expected));
}

#[test]
fn an_export_other_code_calls_is_an_entry() {
    let program = program(&[(
        "main.ts",
        "export function get(): number { return 1; }\nexport const post = (): number => 2;\nexport const other = (): number => 3;\n",
    )]);
    let model = Model::new(&program);
    let exports = [(0, "get".to_owned()), (0, "post".to_owned()), (0, "none".to_owned()), (9, "get".to_owned())];
    let found = reach(&model, &exports, Receivers::Names);
    assert_eq!(names(&model, &found), set(&["get", "module main.ts", "post"]));
}

#[test]
fn a_type_guard_reaches_the_getters_that_its_type_names() {
    const SIZED: &str = "class Sized { get size(): number { return 1; } get other(): number { return 2; } }\n\
        function isSized(value: unknown): value is { size: number } { return value instanceof Sized; }\n\
        const sized: unknown = new Sized();\n";
    let getters = |last: &str| {
        let program = program(&[("main.ts", &format!("{SIZED}{last}"))]);
        let found = reached_in_main(&program, Receivers::Types);
        ["other", "size"].map(|name| found.contains(name))
    };
    assert_eq!(getters("if (isSized(sized)) { show(1); }\n"), [false, true]);
    assert_eq!(getters("show(isSized, sized);\n"), [false, false]);
}

#[test]
fn the_initializer_of_an_unused_binding_reaches_nothing() {
    let program = program(&[(
        "main.ts",
        concat!(
            "function a(): number { return 1; }\nfunction b(): number { return 2; }\nfunction c(): number { return 3; }\n",
            "const unused = { run: a, list: [a], short: a, text: `t`, minus: -1 };\nconst kept = [b];\nconst made = c();\n",
            "const fn = (): number => a();\nshow(kept.length);\nexport { unused, made, fn };\n",
        ),
    )]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Names);
    assert_eq!(names(&model, &found), set(&["b", "c", "module main.ts"]));
    let bindings: BTreeSet<&str> = found.bindings.iter().map(|b| program.symbols[*b].name.as_str()).collect();
    assert_eq!(bindings, BTreeSet::from(["b", "c", "kept", "show"]));
}

const CLASSES: &str = concat!(
    "class Animal { name = label(); speak(): string { return \"\"; } walk(): string { return \"\"; } static make(): Animal { return new Animal(); } static other(): number { return 1; } }\n",
    "class Dog extends Animal { override speak(): string { return super.speak(); } get tail(): number { return 1; } set tail(v: number) { show(v); } unused(): number { return 1; } }\n",
    "class Rock { speak(): string { return \"\"; } weight = 1 }\nclass Never { speak(): string { return \"\"; } }\n",
    "function label(): string { return \"\"; }\n",
);

#[test]
fn methods_are_reached_when_their_class_has_instances_and_their_name_is_used() {
    let text = format!(
        "{CLASSES}const dog = new Dog();\nconst rock = new Rock();\ndog.speak();\ndog.tail = 2;\nshow(rock.weight, dog instanceof Never);\n"
    );
    let program = program(&[("main.ts", &text)]);
    let model = Model::new(&program);
    let by_name = reach(&model, &[], Receivers::Names);
    let common = ["label", "module main.ts", "new Animal", "new Dog", "new Rock", "speak", "tail"];
    assert_eq!(names(&model, &by_name), set(&common));
    let methods = |found: &Reach, class: &str| -> Vec<String> {
        let of = |f: &usize| model.functions[*f].class.is_some_and(|c| program.classes[c].name == class);
        let kept = found.functions.iter().filter(|f| of(f) && model.functions[**f].kind != FunctionKind::Constructor);
        kept.map(|f| model.functions[*f].name.clone()).collect()
    };
    assert_eq!(methods(&by_name, "Rock"), ["speak"]);
    assert_eq!(methods(&by_name, "Animal"), ["speak"], "reached through super");
    assert_eq!(methods(&by_name, "Dog"), ["speak", "tail", "tail"]);
    let by_type = reach(&model, &[], Receivers::Types);
    assert!(methods(&by_type, "Rock").is_empty(), "nothing calls speak on a rock");
    assert_eq!(methods(&by_type, "Dog"), ["speak", "tail", "tail"]);
    let named =
        |found: &BTreeSet<usize>| -> Vec<String> { found.iter().map(|c| program.classes[*c].name.clone()).collect() };
    assert_eq!(named(&by_name.classes), ["Animal", "Dog", "Rock", "Never"]);
    assert_eq!(named(&by_name.instantiated), ["Dog", "Rock"]);
}

#[test]
fn static_members_are_reached_without_instances() {
    let text = format!("{CLASSES}show(Animal.make().name);\n");
    let program = program(&[("main.ts", &text)]);
    for receivers in [Receivers::Names, Receivers::Types] {
        assert_eq!(reached(&program, receivers), set(&["label", "make", "module main.ts", "new Animal"]));
    }
}

#[test]
fn a_static_member_is_reached_when_the_receiver_may_be_its_class() {
    const STORE: &str = "class Store { static read(): number { return 1; } static size = 1; }\n\
        class Wide extends Store { static close(): void {} }\n\
        const from = { read(): number { return 2; }, close(): void {}, left: 1 };\n\
        show(from instanceof Store, from instanceof Wide);\n";
    let is_reached = |receiver: &str| {
        let text = format!("{STORE}function use(one: {receiver}): number {{ return one.read(); }}\nshow(use);\n");
        let program = program(&[("main.ts", &text)]);
        let model = Model::new(&program);
        let found = reach(&model, &[], Receivers::Types);
        let of_store = |id: &usize| {
            let function = &model.functions[*id];
            function.name == "read" && function.class.is_some_and(|class| program.classes[class].name == "Store")
        };
        found.functions.iter().any(of_store)
    };
    let of_the_class = [
        "{ read(): number }",
        "{ read(): number; size: number }",
        "{ read(): number; close(): void }",
        "{ read(): number; name: string; length: number }",
        "{ new (): Store; read(): number }",
        "{ read(): number; left?: number }",
    ];
    assert_eq!(of_the_class.map(is_reached), [true; 6]);
    assert_eq!(["typeof from", "{ read(): number; left: number }"].map(is_reached), [false; 2]);
}

#[test]
fn a_static_member_is_reached_through_super() {
    let text = concat!(
        "class Base { static make(): number { return 1; } own(): void {} }\n",
        "class Derived extends Base { static override make(): number { return super.make(); } }\n",
        "show(Derived.make());\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    assert_eq!(found.functions.iter().filter(|id| model.functions[**id].name == "make").count(), 2);
}

#[test]
fn implicit_calls_reach_conversions_and_protocols() {
    let text = concat!(
        "class Span { *[Symbol.iterator](): Generator<number> { yield 1; } toString(): string { return \"\"; } other(): void {} }\n",
        "const r = new Span();\nfor (const n of r) { show(n, `${r}`); }\n",
    );
    let program = program(&[("main.ts", text)]);
    let expected = ["[Symbol.iterator]", "module main.ts", "new Span", "toString"];
    assert_eq!(reached_in_main(&program, Receivers::Types), set(&expected));
}

#[test]
fn a_member_of_a_symbol_that_the_language_does_not_use_is_reached_by_its_name() {
    const PATTERN: &str = "class Pattern { [Symbol.match](): number { return 1; } [Symbol.matchAll](): number { return 2; } \
        [Symbol.replace](): number { return 3; } [Symbol.search](): number { return 4; } \
        [Symbol.split](): number { return 5; } get [Symbol.toStringTag](): string { return \"\"; } }\n\
        const pattern = new Pattern();\n";
    let of = |last: &str| {
        let program = program(&[("main.ts", &format!("{PATTERN}{last}"))]);
        let mut found = reached_in_main(&program, Receivers::Types);
        found.retain(|name| name.starts_with('['));
        found
    };
    assert_eq!(of("show(pattern);\n"), set(&["[Symbol.toStringTag]"]));
    assert_eq!(of("show(pattern[Symbol.replace]());\n"), set(&["[Symbol.replace]", "[Symbol.toStringTag]"]));
    let read = "const split = pattern[Symbol.split];\nshow(split);\n";
    assert_eq!(of(read), set(&["[Symbol.split]", "[Symbol.toStringTag]"]));
}

#[test]
fn a_member_of_a_sink_is_reached_where_code_calls_it_and_not_by_its_name() {
    // The library calls those of the sinks that it gets through their interface, as `through` does.
    let text = concat!(
        "interface Sink { write(chunk: number): void; close?(): void }\n",
        "class Given { total = 0; write(chunk: number): void { this.total += chunk; } close(): void {} abort(): void {} }\n",
        "class Page { text = \"\"; write(key: string, chunk: string): void { this.text += key + chunk; } }\n",
        "function through(sink: Sink): void { sink.write(1); sink.close?.(); }\n",
        "through(new Given());\nshow(new Page().text);\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let methods = |class: &str| -> BTreeSet<&str> {
        let of = |id: &&usize| model.functions[**id].class.is_some_and(|of| program.classes[of].name == class);
        let kept = found.functions.iter().filter(of).map(|id| &model.functions[*id]);
        kept.filter(|function| function.kind == FunctionKind::Method).map(|function| function.name.as_str()).collect()
    };
    assert_eq!(methods("Given"), BTreeSet::from(["close", "write"]));
    assert_eq!(methods("Page"), BTreeSet::new());
}

#[test]
fn classes_and_functions_written_as_values_are_reached_where_they_are_written() {
    let text = concat!(
        "const Made = class { go(): number { return 1; } };\nconst named = function self(n: number): number { return n > 0 ? self(n - 1) : 0; };\n",
        "function outer(): number {\n  const nested = (): number => 1;\n  function hidden(): number { return 2; }\n  return [1].map((x) => x).length + nested();\n}\n",
        "const holder = { method(): number { return 1; }, get it(): number { return 2; } };\n",
        "show(new Made().go(), named(1), outer(), holder.it);\n",
        "export { Made as Renamed };\n",
    );
    let program = program(&[("main.ts", text)]);
    let expected = [
        "",
        "go",
        "it",
        "map",
        "method",
        "module main.ts",
        "module rt:errors.ts",
        "module rt:lang/array.ts",
        "module rt:lang/collections.ts",
        "module rt:lang/date.ts",
        "module rt:lang/globals.ts",
        "module rt:lang/intl.ts",
        "module rt:lang/iterator.ts",
        "module rt:lang/math.ts",
        "module rt:lang/native.ts",
        "module rt:lang/number.ts",
        "module rt:lang/symbol.ts",
        "nested",
        "new Error",
        "new Made",
        "outer",
        "self",
        "toString",
    ];
    assert_eq!(reached(&program, Receivers::Types), set(&expected));
}

#[test]
fn members_of_unknown_generic_and_nominal_receivers_reach_what_they_admit() {
    let text = concat!(
        "class A { private k = 1; run(): number { return this.k; } }\nclass B { private k = 1; run(): number { return this.k; } }\n",
        "class Box<T extends { run(): number }> { constructor(readonly item: T) {} go(): number { return this.item.run(); } }\n",
        "const a = new A();\nconst boxes: Box<A>[] = [new Box(a)];\nfor (const box of boxes) { show(box.go()); }\nexport const b = new B();\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let runs = found.functions.iter().filter(|f| model.functions[**f].name == "run").count();
    assert_eq!(runs, 2, "the constraint of T admits both classes");
    assert!(names(&model, &found).contains("go"));
}

/// The classes whose `run` a call through the interface `Holder` with the member `value: {held}` reaches.
fn runs_of(held: &str) -> BTreeSet<String> {
    let classes = [
        ("Text", "string"),
        ("Count", "number"),
        ("Call", "() => void"),
        ("Id", "symbol"),
        ("Item", "Thing"),
        ("List", "string[]"),
    ];
    let classes = classes.map(|(name, ty)| {
        let run = format!("run(): void {{ run{name}(); }}");
        format!(
            "export class {name} {{ constructor(readonly value: {ty}) {{}} {run} }}\nfunction run{name}(): void {{}}\n"
        )
    });
    let text = format!(
        "interface Thing {{ readonly name: string; readonly size: number }}\n{}\n\
         interface Holder {{ readonly value: {held}; run(): void }}\n\
         export function go(holder: Holder): void {{ holder.run(); }}\n\
         new Text(\"\"); new Count(1); new Call(() => {{}}); new Id(Symbol.iterator); new Item({{ name: \"\", size: 1 }}); new List([]);\n\
         declare const holder: Holder;\ngo(holder);\n",
        classes.join("")
    );
    let program = program(&[("main.ts", &text)]);
    let reached = reached(&program, Receivers::Types);
    reached
        .into_iter()
        .filter_map(|name| name.strip_prefix("run").filter(|n| !n.is_empty()).map(str::to_owned))
        .collect()
}

#[test]
fn a_value_that_is_no_object_is_of_the_object_types_of_its_members_alone() {
    // An object may have more members than its type says, so `Item` is always one of them.
    let cases: [(&str, &[&str]); 10] = [
        ("{ pop(): string | undefined }", &["Item", "List"]),
        ("{ readonly name: string }", &["Call", "Item"]),
        ("{ readonly size: number }", &["Item"]),
        ("{ readonly length: number }", &["Call", "Item", "List", "Text"]),
        ("{ readonly length: string }", &["Item"]),
        ("{ toFixed(): string }", &["Count", "Item"]),
        ("{ trim(): string }", &["Item", "Text"]),
        ("{ readonly description: string | undefined }", &["Id", "Item"]),
        ("{ toString(): string }", &["Call", "Count", "Id", "Item", "List", "Text"]),
        ("{ readonly name: string; readonly size: number }", &["Item"]),
    ];
    for (held, expected) in cases {
        let found = runs_of(held);
        assert_eq!(found.iter().map(String::as_str).collect::<Vec<_>>(), expected, "{held}");
    }
}

#[test]
fn components_and_patterns_use_their_names() {
    let text = concat!(
        "class Point { x = 1; get y(): number { return 2; } get z(): number { return 3; } }\n",
        "const { y, ...rest } = new Point();\nlet w = 0;\n({ x: w } = new Point());\n[w = 1] = [2];\nshow(y, rest.x, w);\n",
    );
    let program = program(&[("main.ts", text)]);
    assert_eq!(reached(&program, Receivers::Types), set(&["module main.ts", "new Point", "y"]));
}

#[test]
fn the_members_the_language_and_the_streams_call_are_reached() {
    let text = concat!(
        "class Steps { next(): { done: boolean; value: number } { return { done: true, value: 1 }; } idle(): void {} }\n",
        "class Over { [Symbol.iterator](): Steps { return new Steps(); } }\n",
        "class Source { pull(): void {} other(): void {} }\n",
        "for (const n of new Over()) { show(n); }\nshow(new ReadableStream(new Source()));\n",
    );
    let found = reached(&program(&[("main.ts", text)]), Receivers::Types);
    for (name, is_reached) in [("next", true), ("pull", true), ("idle", false), ("other", false)] {
        assert_eq!(found.contains(name), is_reached, "{name}");
    }
}
