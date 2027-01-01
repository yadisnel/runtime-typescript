//! Devirtualization: which calls are direct, and what the others call.

use std::collections::{BTreeSet, HashMap};

use rtc_analysis::dce::live;
use rtc_analysis::devirt::{Target, Targets, Why, devirtualize, vtable};
use rtc_analysis::model::{FunctionKind, Model};
use rtc_analysis::reach::{Receivers, reach};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::ir::Program;
use rtc_types::{File, Linked, check_linked};

mod support;

use support::program;

/// The declarations that a new project has.
const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");

fn targets(program: &Program) -> (Model<'_>, Targets) {
    let model = Model::new(program);
    let found = reach(&model, &[], Receivers::Types);
    let targets = devirtualize(&model, &found);
    (model, targets)
}

/// The program of `text`, which may name the numeric types of the compiler, as those of a project may.
fn native_program(text: &str) -> Program {
    let file = File { name: "main.ts", text };
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let checked = check_linked(vec![Linked { file, module, imports: HashMap::new() }], ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, [], "the program has type errors");
    checked.program
}

/// `Class.name`, or the name of a function outside classes; `new Class` for a constructor.
fn shown(model: &Model<'_>, id: usize) -> String {
    let info = &model.functions[id];
    let class = info.class.map(|c| model.program.classes[c].name.as_str()).unwrap_or_default();
    match (info.kind, class) {
        (FunctionKind::Constructor, class) => format!("new {class}"),
        (_, "") => info.name.clone(),
        (_, class) => format!("{class}.{}", info.name),
    }
}

/// The decision of the call whose text starts with `call`: its kind, the functions it may call and why.
fn decision(text: &str, call: &str) -> (String, Why) {
    decision_in(&program(&[("main.ts", text)]), text, call)
}

/// The same in `program`, whose `main.ts` is `text`.
fn decision_in(program: &Program, text: &str, call: &str) -> (String, Why) {
    let (model, targets) = targets(program);
    let at = u32::try_from(text.find(call).expect("the call")).expect("a short text") + 1;
    let file = program.modules.iter().find(|module| module.name == "main.ts").expect("the program").file;
    let here = targets.calls.iter().filter(|(node, _)| node.file == file && node.lo == at);
    let found = here.max_by_key(|(node, _)| node.hi);
    let (_, decision) = found.expect("the decision");
    let names = |ids: &[usize]| ids.iter().map(|id| shown(&model, *id)).collect::<Vec<_>>().join(" ");
    let target = match &decision.target {
        Target::Direct(id) => format!("direct {}", shown(&model, *id)),
        Target::Virtual { slot, methods } => format!("slot {slot} {}", names(methods)),
        Target::ByClass(found) => format!("by class {}", names(&found.iter().map(|(_, f)| *f).collect::<Vec<_>>())),
        Target::Value => "value".to_owned(),
        Target::Mixed(methods) => format!("mixed {}", names(methods)),
        Target::Native => "native".to_owned(),
    };
    (target, decision.why)
}

const SHAPES: &str = concat!(
    "abstract class Shape { name(): string { return \"\"; } abstract area(): number; twice(): number { return this.area() * 2; } }\n",
    "class Circle extends Shape { area(): number { return 1; } }\n",
);
const SQUARE: &str =
    "class Square extends Shape { area(): number { return 2; } static unit(): Square { return new Square(); } }\n";

#[test]
fn an_abstract_class_with_one_subclass_has_direct_calls() {
    let text = format!("{SHAPES}function f(p: Shape): number {{ return p.area(); }}\nconsole.log(f(new Circle()));\n");
    assert_eq!(decision(&text, "p.area()"), ("direct Circle.area".to_owned(), Why::OneImplementation));
    assert_eq!(decision(&text, "f(new"), ("direct f".to_owned(), Why::Named));
    assert_eq!(decision(&text, "new Circle()"), ("direct new Circle".to_owned(), Why::Fixed));
}

#[test]
fn the_getter_that_gives_a_called_function_is_live() {
    let program = program(&[(
        "main.ts",
        concat!(
            "class Bell { get tone(): () => string { return () => \"\"; } get other(): () => string { return () => \"\"; } \n",
            "static get ring(): () => string { return () => \"\"; } static get rest(): () => string { return () => \"\"; } }\n",
            "class Gong extends Bell { override get tone(): () => string { return () => \"\"; } }\n",
            "const bells: Bell[] = [new Bell(), new Gong()];\nfor (const bell of bells) { show(bell.tone()); }\nshow(Bell.ring());\n",
        ),
    )]);
    let (model, targets) = targets(&program);
    let live = live(&model, &[], &targets);
    let getters = live.functions.iter().filter(|id| model.functions[**id].kind == FunctionKind::Getter);
    let named: BTreeSet<String> = getters.map(|id| shown(&model, *id)).collect();
    assert_eq!(named, ["Bell.ring", "Bell.tone", "Gong.tone"].map(str::to_owned).into());
}

#[test]
fn an_overridden_method_goes_through_its_slot_unless_the_class_is_known() {
    let text = format!(
        "{SHAPES}{SQUARE}function f(p: Shape): number {{ return p.area() + p.twice(); }}\nconst own = new Circle();\nlet other: Shape = new Circle();\nother = Square.unit();\nconsole.log(f(own), own.area(), other.area(), new Square().area(), s2()?.area());\nfunction s2(): Shape | undefined {{ return other; }}\n"
    );
    let virtual_call = ("slot 1 Circle.area Square.area".to_owned(), Why::Overridden);
    assert_eq!(decision(&text, "p.area()"), virtual_call);
    assert_eq!(decision(&text, "this.area()"), virtual_call);
    assert_eq!(decision(&text, "other.area()"), virtual_call);
    assert_eq!(decision(&text, "s2()?.area()"), virtual_call);
    assert_eq!(decision(&text, "p.twice()"), ("direct Shape.twice".to_owned(), Why::OneImplementation));
    assert_eq!(decision(&text, "own.area()"), ("direct Circle.area".to_owned(), Why::KnownClass));
    assert_eq!(decision(&text, "new Square().area()"), ("direct Square.area".to_owned(), Why::KnownClass));
    assert_eq!(decision(&text, "Square.unit()"), ("direct Square.unit".to_owned(), Why::Fixed));
}

#[test]
fn a_class_without_instances_does_not_count() {
    let text = format!(
        "{SHAPES}class Square extends Shape {{ area(): number {{ return 2; }} static sides(): number {{ return 4; }} }}\nfunction f(p: Shape): number {{ return p.area(); }}\nconsole.log(f(new Circle()), Square.sides());\n"
    );
    assert_eq!(decision(&text, "p.area()").0, "direct Circle.area");
}

#[test]
fn classes_without_a_common_ancestor_are_told_by_their_type() {
    let text = concat!(
        "interface Runs { run(): void }\nclass A { run(): void {} }\nclass B { run(): void {} other(): void {} }\n",
        "function f(r: Runs): void { r.run(); }\nf(new A());\nf(new B());\n",
    );
    assert_eq!(decision(text, "r.run()"), ("by class A.run B.run".to_owned(), Why::Overridden));
}

#[test]
fn functions_objects_hold_are_values() {
    let text = concat!(
        "interface Runs { run(): number }\nclass A { run(): number { return 1; } }\nclass Holder { run = (): number => 2 }\n",
        "function f(r: Runs): number { return r.run(); }\nconsole.log(f(new A()), f({ run: () => 3 }));\n",
        "const only: { go(): number } = { go: () => 4 };\nconst g = [(): number => 5];\nconsole.log(only.go(), g[0]!(), new Holder().run());\n",
        "function call(k: () => number): number { return k(); }\nconsole.log(call(() => 1), g[\"length\"]);\n",
    );
    assert_eq!(decision(text, "r.run()"), ("mixed A.run".to_owned(), Why::Held));
    assert_eq!(decision(text, "only.go()"), ("value".to_owned(), Why::Held));
    assert_eq!(decision(text, "g[0]!()"), ("value".to_owned(), Why::Held));
    assert_eq!(decision(text, "new Holder().run()"), ("value".to_owned(), Why::Held));
    assert_eq!(decision(text, "k()"), ("value".to_owned(), Why::Held));
    assert_eq!(decision(text, "console.log(f"), ("direct log".to_owned(), Why::Named));
}

#[test]
fn a_computed_key_calls_any_of_the_members_it_may_name() {
    let text = concat!(
        "class A { one(): number { return 1; } two(): number { return 2; } static up() { return 3; } static down() { return 4; } }\n",
        "function f(a: A, key: \"one\" | \"two\", way: \"up\" | \"down\"): number { return a[key]() + A[way]() + a[\"one\"](); }\n",
        "console.log(f(new A(), \"two\", \"up\"));\n",
    );
    assert_eq!(decision(text, "a[key]()"), ("mixed A.one A.two".to_owned(), Why::Keyed));
    assert_eq!(decision(text, "A[way]()"), ("mixed A.up A.down".to_owned(), Why::Keyed));
    assert_eq!(decision(text, "a[\"one\"]()"), ("direct A.one".to_owned(), Why::OneImplementation));
}

#[test]
fn super_calls_and_statics_are_direct() {
    let text = concat!(
        "class A { constructor(readonly n: number) {} m(): number { return 1; } static s = (): number => 1; }\n",
        "class B extends A { constructor() { super(1); } override m(): number { const f = () => super.m(); return f(); } }\n",
        "class E extends Error { constructor() { super(\"x\"); } }\n",
        "console.log(new B().m(), A.s(), new E().message);\n",
    );
    assert_eq!(decision(text, "super(1)"), ("direct new A".to_owned(), Why::Fixed));
    assert_eq!(decision(text, "super.m()"), ("direct A.m".to_owned(), Why::Fixed));
    assert_eq!(decision(text, "super(\"x\")"), ("direct new Error".to_owned(), Why::Fixed));
    assert_eq!(decision(text, "A.s()"), ("value".to_owned(), Why::Held));
}

#[test]
fn a_static_called_through_this_is_the_one_of_the_classes_that_inherit_it() {
    let text = "class A { static one() { return 1; } static two() { return 2; } static held = () => 3;\n  static all() { return this.one() + this.two() + this.held(); } }\nclass B extends A { static override two() { return 4; } }\nconsole.log(A.all(), B.all());\n";
    assert_eq!(decision(text, "this.one()"), ("direct A.one".to_owned(), Why::OneImplementation));
    assert_eq!(decision(text, "this.two()"), ("by class A.two B.two".to_owned(), Why::Overridden));
    assert_eq!(decision(text, "this.held()"), ("value".to_owned(), Why::Held));
}

#[test]
fn the_slots_of_a_class_follow_those_of_its_base() {
    let text = concat!(
        "class A { b(): void {} a(): void {} #p(): void {} static s(): void {} get g(): number { return 1; } q(): void { this.#p(); } }\n",
        "class B extends A { c(): void {} override a(): void {} }\nexport const b = new B();\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let class = program.classes.iter().position(|c| c.name == "B").expect("the class");
    let names: Vec<String> = vtable(&model, class).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["b", "a", "g", "q", "c"]);
}

#[test]
fn the_calls_of_used_bindings_have_their_targets() {
    let text = "const run = { go: (): number => f() };\nfunction f(): number { return 1; }\nconsole.log(run.go());\n";
    assert_eq!(decision(text, "f()").0, "direct f");
}

#[test]
fn an_object_that_may_be_of_the_library_has_no_direct_call() {
    let text = concat!(
        "interface Listed { at(i: number): number | undefined }\nclass Own { at(i: number): number { return i; } get(k: string): string { return k; } }\n",
        "class Bag { held = 0; at(i: number): number { return i; } }\nfunction f(list: Listed): unknown { return list.at(0); }\n",
        "function g(bag: Bag): number { return bag.at(0); }\nfunction h(open: Bag | string): unknown { return open.at(1); }\n",
        "const map = new Map<string, number>();\nconsole.log(f([1]), f(new Own()), g(new Bag()), h(\"a\"), map.get(\"a\"), [1].at(0), new Own().toString());\n",
        "const held = { get: (k: string): string => k };\nconsole.log(held.get(\"a\"));\n",
    );
    assert_eq!(decision(text, "list.at(0)"), ("mixed at Own.at Bag.at".to_owned(), Why::MaybeLibrary));
    assert_eq!(decision(text, "bag.at(0)"), ("direct Bag.at".to_owned(), Why::OneImplementation));
    assert_eq!(decision(text, "open.at("), ("mixed at Bag.at".to_owned(), Why::MaybeLibrary));
    assert_eq!(decision(text, "map.get("), ("direct Map.get".to_owned(), Why::KnownClass));
    assert_eq!(decision(text, "[1].at(0)"), ("direct at".to_owned(), Why::Named));
    assert_eq!(decision(text, "new Own().toString()"), ("native".to_owned(), Why::Library));
    assert_eq!(decision(text, "held.get("), ("mixed Map.get Own.get".to_owned(), Why::Held));
}

#[test]
fn a_method_that_takes_a_number_is_not_one_that_takes_an_integer_or_a_text() {
    let text = concat!(
        "class Texts { put(v: string | i64): void {} }\nclass Numbers { put(v: f64): void {} }\nclass Small { put(v: i32): void {} }\n",
        "interface Mixed { put(v: string | i64): void }\ninterface Whole { put(v: f64): void }\n",
        "function f(mixed: Mixed, whole: Whole): void { mixed.put(\"a\"); whole.put(1); }\n",
        "f(new Texts(), new Numbers());\nnew Small().put(1);\nexport {};\n",
    );
    let program = native_program(text);
    // The methods relate in either direction, and an `i32` is a value of the types of both.
    assert_eq!(decision_in(&program, text, "mixed.put(").0, "by class Texts.put Small.put");
    assert_eq!(decision_in(&program, text, "whole.put(").0, "by class Numbers.put Small.put");
}

#[test]
fn a_method_that_takes_an_object_is_not_one_that_takes_an_unlike_object() {
    let text = concat!(
        "interface Row { name: string; size?: number }\ninterface Wide { name: string; more: number }\ninterface Job { run(): void }\n",
        "class Rows { put(v: Row): void {} }\nclass Wides { put(v: Wide): void {} }\nclass Jobs { put(v: Job): void {} }\n",
        "class Ids { put(v: { name: number }): void {} }\nclass Anys { put(v: unknown): void {} }\n",
        "class Boths { put(v: Job & { name: string }): void {} }\nclass Generic<T extends Job> { put(v: T): void {} }\n",
        "interface Takes { put(v: Row): void }\nfunction f(into: Takes, row: Row): void { into.put(row); }\n",
        "f(new Rows(), { name: \"a\" });\nnew Wides().put({ name: \"b\", more: 1 });\nnew Ids().put({ name: 1 });\nnew Anys().put(1);\n",
        "const job = { name: \"\", run(): void {} };\nnew Jobs().put(job);\nnew Boths().put(job);\nnew Generic<Job>().put(job);\n",
    );
    // One with more properties is taken, and so is one whose type does not say all of them.
    let all = "by class Rows.put Wides.put Anys.put Boths.put Generic.put";
    assert_eq!(decision(text, "into.put(").0, all);
}
