//! Inlining decisions (008 T012, FR-009, `contracts/inlining.md`).

use std::collections::BTreeSet;

use rtc_analysis::devirt::devirtualize;
use rtc_analysis::inline::{Why, decide};
use rtc_analysis::model::Model;
use rtc_analysis::reach::{Receivers, reach};

mod support;

use support::program;

/// The decisions of the calls of the function `name`: whether each is inlined and why.
fn of(text: &str, name: &str, exports: &[&str]) -> Vec<(bool, Why)> {
    let program = program(&[("main.tsx", text)]);
    let model = Model::new(&program);
    let named: Vec<(usize, String)> = exports.iter().map(|n| (0, (*n).to_owned())).collect();
    let found = reach(&model, &named, Receivers::Types);
    let targets = devirtualize(&model, &found);
    let id = |name: &str| model.functions.iter().position(|f| f.name == name).expect("the function");
    let exported: BTreeSet<usize> = exports.iter().map(|n| id(n)).collect();
    let decisions = decide(&model, &found, &targets, &exported);
    decisions.values().filter(|d| d.function == id(name)).map(|d| (d.inline, d.why)).collect()
}

/// A body of `size` instructions at least.
fn long(size: usize) -> String {
    "n = n + 1; ".repeat(size / 3 + 1)
}

#[test]
fn small_functions_are_inlined_and_large_ones_are_not() {
    let text = format!(
        "function small(n: number): number {{ return n + 1; }}\nfunction large(n: number): number {{ {} return n; }}\nconsole.log(small(1), small(2), large(1), large(2), {});\n",
        long(40),
        (0..20).map(|i| i.to_string()).collect::<Vec<_>>().join(", ")
    );
    assert_eq!(of(&text, "small", &[]), [(true, Why::Small); 2]);
    assert_eq!(of(&text, "large", &[]), [(false, Why::Large); 2]);
}

#[test]
fn a_function_called_once_is_inlined_whatever_its_size() {
    let body = long(60);
    let once = format!("function f(n: number): number {{ {body} return n; }}\nconsole.log(f(1));\n");
    assert_eq!(of(&once, "f", &[]), [(true, Why::CalledOnce)]);
    let value = format!("{once}const kept = [f];\nconsole.log(kept.length);\n");
    assert_eq!(of(&value, "f", &[]), [(false, Why::Large)]);
    let exported = once.replace("function f", "export function f");
    assert_eq!(of(&exported, "f", &["f"]), [(false, Why::Large)]);
}

#[test]
fn a_function_in_a_cycle_of_calls_is_never_inlined() {
    let text = concat!(
        "function own(n: number): number { return n > 0 ? own(n - 1) : 0; }\n",
        "function even(n: number): boolean { return n === 0 || odd(n - 1); }\nfunction odd(n: number): boolean { return n !== 0 && even(n - 1); }\n",
        "function through(n: number): number { return n > 0 ? [n].map((x) => through(x - 1)).length : 0; }\n",
        "console.log(own(1), even(2), through(1));\n",
    );
    assert_eq!(of(text, "own", &[]), [(false, Why::Recursive); 2]);
    assert_eq!(of(text, "odd", &[]), [(false, Why::Recursive)]);
    assert_eq!(of(text, "through", &[]), [(false, Why::Recursive); 2]);
}

#[test]
fn a_function_that_suspends_is_not_inlined() {
    let text = concat!(
        "async function a(): Promise<number> { return 1; }\nfunction* g(): Generator<number, void, unknown> { yield 1; }\n",
        "for (const n of g()) { console.log(n); }\nvoid a();\n",
    );
    assert_eq!(of(text, "a", &[]), [(false, Why::Suspends)]);
    assert_eq!(of(text, "g", &[]), [(false, Why::Suspends)]);
}

#[test]
fn a_caller_grows_to_four_times_its_size() {
    let text = format!(
        "function f(n: number): number {{ {} return n; }}\nfunction caller(): void {{ f(1); f(2); f(3); f(4); }}\ncaller();\ncaller();\n",
        long(24)
    );
    let found = of(&text, "f", &[]);
    assert!(found.contains(&(true, Why::Small)), "{found:?}");
    assert!(found.contains(&(false, Why::Growth)), "{found:?}");
}

#[test]
fn a_closure_written_for_a_function_of_the_library_is_inlined() {
    let text = concat!(
        "const xs = [1, 2];\nconst named = function each(x: number): number { return x; };\n",
        "console.log(xs.map((x) => x + 1), xs.filter(function odd(x) { return x > 1; }), xs.map(named), xs.map(async (x) => x));\n",
        "const later = Promise.resolve(1).then((x: number) => x);\nvoid later;\nconsole.log(xs.concat([3]), [].join());\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let decisions = decide(&model, &found, &devirtualize(&model, &found), &BTreeSet::new());
    let whys: Vec<(bool, Why)> =
        decisions.values().filter(|d| model.functions[d.function].node.file == 0).map(|d| (d.inline, d.why)).collect();
    assert_eq!(whys, [(true, Why::ClosureArgument), (true, Why::ClosureArgument), (false, Why::Suspends)]);
}

#[test]
fn a_function_with_callers_that_are_not_calls_is_not_called_once() {
    let body = long(60);
    let text = format!(
        "class A {{ m(n: number): number {{ {body} return n; }} next(n: number): number {{ {body} return n; }} once(n: number): number {{ {body} return n; }} }}\nconst a = new A();\nconst held = a.m;\nconsole.log(a.m(1), a.next(1), a.once(1), held);\n"
    );
    assert_eq!(of(&text, "m", &[]), [(false, Why::Large)]);
    assert_eq!(of(&text, "next", &[]), [(false, Why::Large)]);
    assert_eq!(of(&text, "once", &[]), [(true, Why::CalledOnce)]);
}

#[test]
fn a_component_that_an_element_names_is_not_called_once() {
    let text = format!(
        "function Row(n: {{ n: number }}): unknown {{ {} return n; }}\nconsole.log(Row({{ n: 1 }}), <Row n={{2}} />);\n",
        "console.log(n.n); ".repeat(20)
    );
    assert_eq!(of(&text, "Row", &[]), [(false, Why::Large)]);
}

#[test]
fn the_methods_that_the_class_of_the_receiver_tells_are_inlined_together() {
    let text = concat!(
        "class A { readonly is = \"a\"; read(by: { a: (n: number) => string }): string { return by.a(1); } }\n",
        "class B { readonly is = \"b\"; read(by: { a: (n: number) => string }): string { return by.a(2); } }\n",
        "function of(n: number): A | B { return n > 1 ? new A() : new B(); }\n",
        "console.log(of(1).read({ a: (n) => `${n}` }), of(2).read({ a: (n) => `${n + 1}` }));\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let decisions = decide(&model, &found, &devirtualize(&model, &found), &BTreeSet::new());
    let whys = |name: &str| {
        let own = decisions.values().filter(|d| model.functions[d.function].name.ends_with(name));
        own.map(|d| (d.inline, d.why)).collect::<Vec<_>>()
    };
    assert_eq!(whys("read"), [(true, Why::Small); 2]);
    let closures = decisions.values().filter(|d| d.why == Why::ClosureArgument && d.inline);
    assert_eq!(closures.count(), 2);
}

#[test]
fn a_function_with_several_overloads_is_inlined() {
    let text = concat!(
        "function size(): number;\nfunction size(of: string): number;\nfunction size(of: string, by: number): number;\n",
        "function size(of = \"\", by = 1): number { return of.length * by; }\n",
        "console.log(size(), size(\"a\"), size(\"a\", 2));\n",
    );
    assert_eq!(of(text, "size", &[]), [(true, Why::Small); 3]);
}

#[test]
fn a_generic_function_with_overloads_of_another_file_is_inlined() {
    let library = concat!(
        "export class Box<T> { readonly value: T; constructor(value: T) { this.value = value; } }\n",
        "export function box(): Box<undefined>;\nexport function box<T>(value: T): Box<T>;\n",
        "export function box<T>(value?: T): Box<T | undefined> { return new Box(value); }\n",
    );
    let text = "import { box } from \"./box.ts\";\nconsole.log(box().value, box(1).value);\n";
    let program = program(&[("main.ts", text), ("box.ts", library)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let decisions = decide(&model, &found, &devirtualize(&model, &found), &BTreeSet::new());
    let calls = decisions.values().filter(|decision| model.functions[decision.function].name == "box");
    assert_eq!(calls.map(|decision| (decision.inline, decision.why)).collect::<Vec<_>>(), [(true, Why::Small); 2]);
}

#[test]
fn a_closure_given_to_an_inlined_function_is_inlined_with_it() {
    let text = concat!(
        "function twice(f: (n: number) => number): number { return f(1) + 1; }\n",
        "console.log(twice((n) => n * 2), twice(function (n) { return n * 3; }));\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let decisions = decide(&model, &found, &devirtualize(&model, &found), &BTreeSet::new());
    let closures = decisions.values().filter(|d| d.why == Why::ClosureArgument && d.inline);
    assert_eq!(closures.count(), 2);
}
