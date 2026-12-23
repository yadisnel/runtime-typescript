//! What the lowering says about a construct without a rule, and what it leaves out: the function that holds it, with the
//! functions written inside it, and nothing else.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::verify::verify;
use rtc_lower::{Lowered, Options, lower};
use rtc_types::{File, check};

fn lowered(text: &str, options: Options) -> Lowered {
    let files = [File { name: "main.ts", text }];
    let program = check(&files).link().program;
    let handlers = ["f", "bad", "good"].map(|name| (0, name.to_owned())).to_vec();
    let analysis = analyze(&program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    lower(analysis, &files, options)
}

/// What has no rule in a function whose body is `body`.
fn reasons(params: &str, body: &str) -> Vec<String> {
    let lowered = lowered(&format!("export function f({params}) {{\n{body}\n}}\n"), Options::default());
    lowered.unsupported.into_iter().map(|u| u.what).collect()
}

/// Checks what has no rule in functions, each with its parameters, its body and the only reason.
fn assert_reasons(cases: &[(&str, &str, &str)]) {
    let found = cases.iter().map(|(params, body, expected)| (params, body, expected, reasons(params, body)));
    let wrong: Vec<_> = found.filter(|(.., expected, found)| found != &[**expected]).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_construct_without_a_rule_is_named() {
    let cases = [
        ("a: number[]", "a.toLocaleString();", "the method `toLocaleString` of an array"),
        (
            "a: { n: number }",
            "const o = { n: 1 }; const b: { n: number | string } = o; b.n = \"x\";",
            "a write of str where a f64 is kept",
        ),
        ("a: { b?: number }", "({ get b() { return 1; }, ...a });", "a spread that may replace an accessor"),
        ("a: symbol", "a;", "a value of type `symbol`"),
        ("a: [number, string?]", "a;", "a tuple with optional or rest elements"),
        ("g: (...a: [number] | [string, string]) => void", "g(1);", "this type of a rest parameter"),
        (
            "g: ((...a: string[]) => void) | ((a: string, b: string) => void)",
            "g(\"a\", \"b\");",
            "a union of functions with a rest parameter",
        ),
        (
            "g: { (a: string): void; (a: number, ...b: number[]): void }",
            "g;",
            "a function with overloads and a rest parameter as a value",
        ),
        (
            "a: number[]",
            "const g = (x: number) => x; g(...a);",
            "a spread of any length where each value has its place",
        ),
        ("g: (n: number) => void", "g.name;", "the `name` of a function that is not named here"),
        ("g: (n: number) => void", "g.length;", "the `length` of a function that is not named here"),
        (
            "",
            "class A { static n = 1; static m(): number { return this.n; } } class B {} A.m.call(B);",
            "a class without this static method as its receiver",
        ),
        ("n: number", "enum E { A = 0 / 0 } E[n];", "the names of an enum with a `NaN`"),
        ("s: string", "s.localeCompare(s);", "this member of a string"),
        ("", "/a/;", "this kind of literal"),
        ("a: string", "a & a;", "`&` on these values"),
        ("g: <T>(t: T) => T", "g;", "a generic function as a value"),
        ("", "const o = { m<T>(t: T): T { return t; } }; o.m(1);", "a generic function as a value"),
        ("", "function* g(): Generator<number> { yield 1; }", "a generator"),
    ];
    assert_reasons(&cases);
}

#[test]
fn a_list_without_a_rule_is_named() {
    let cases = [
        (
            "a: number[]",
            "const o: { join(): string } = a; o.join();",
            "the member `join` of an object that may be a list",
        ),
        (
            "a: number[]",
            "const o: { length: number } = a; o.length = 0;",
            "a write of the length of an object that may be a list",
        ),
        ("a: number[]", "const o: object = a; `${o}`;", "the text of an object that may be a list"),
        (
            "a: number[]",
            "const i: Iterable<number> = a; i[Symbol.iterator]();",
            "a member of an `Iterable` that may be a list",
        ),
        ("a: number[]", "const i: Iterable<number> = a; `${i}`;", "the text of an `Iterable` that may be a list"),
        (
            "a: number[]",
            "const i: Iterable<number> = a; Object.keys(i);",
            "the properties of an `Iterable` that may be a list",
        ),
        ("p: [number, number]", "const a: number[] = p;", "a tuple as an array"),
        (
            "",
            "let a: number[] | string[]; let b: number[] | string[]; a = b = [];",
            "a conversion from array<undefined> to union<0>",
        ),
        ("p: [number, number], c: boolean", "const a: number[] = c ? p : [];", "a tuple as an array"),
    ];
    assert_reasons(&cases);
}

#[test]
fn a_class_without_a_rule_is_named() {
    let cases = [
        ("class A { *m(): Generator<number> { yield 1; } }\nnew A().m();", "a generator"),
        ("class A { n = 1; }\nconst a = [1] instanceof Array;", "an `instanceof` of this value"),
        ("new Date();", "the global `Date`"),
        ("class Cache extends Map<string, number> {}\nnew Cache().get(\"a\");", "a class that extends this value"),
        (
            "class Cache<K> extends Map<K, number> { n = 1; override get(key: K): number { return super.get(key) ?? this.n; } }\nconst c = new Cache<string>([[\"a\", 1]]);\nc.get(\"a\"); c.size; c instanceof Map;",
            "a class that extends this value",
        ),
        (
            "class Count extends Iterator<number> { next() { return { done: true as const, value: undefined }; } }\nfor (const n of new Count()) n.toFixed();",
            "a class that extends this value",
        ),
    ];
    let mut wrong = Vec::new();
    for (text, expected) in cases {
        let found: Vec<String> = lowered(text, Options::default()).unsupported.into_iter().map(|u| u.what).collect();
        if !found.iter().any(|what| what == expected) {
            wrong.push((text, expected, found));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn only_the_function_with_the_construct_is_left_out() {
    let text = "export function bad(): void {\n  const inner = () => 1;\n  inner();\n  /a/;\n}\nexport function good(): number {\n  return 1;\n}\n";
    let lowered = lowered(text, Options::default());
    let module = &lowered.program.modules[0];
    let names: Vec<&str> = module.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["main.ts#good", "main.ts#@init"]);
    assert_eq!((lowered.unsupported.len(), lowered.unsupported[0].file), (1, 0));
    assert_eq!(verify(module), Ok(()));
}

#[test]
fn debugger_traps_only_in_development() {
    let text = "export function f(): void {\n  debugger;\n}\n";
    for (release, traps) in [(false, true), (true, false)] {
        let lowered = lowered(text, Options { release });
        let printed = rtc_ir::printer::print(&lowered.program.modules[0]);
        assert_eq!(printed.contains("breakpoint"), traps, "{printed}");
    }
}
