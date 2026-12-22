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

#[test]
fn a_construct_without_a_rule_is_named() {
    let cases = [
        ("a: number[]", "a.toLocaleString();", "the method `toLocaleString` of an array"),
        ("a: [number]", "const [x, ...y] = a;", "an array pattern on this value"),
        ("a: number[]", "const b: (number | string)[] = a;", "a conversion from array<f64> to array<union<0>>"),
        (
            "a: { n: number }",
            "const o = { n: 1 }; const b: { n: number | string } = o; b.n = \"x\";",
            "a write of str where a f64 is kept",
        ),
        ("g: () => void, h: () => void", "g === h;", "the equality of values of type closure<() -> void>"),
        ("a: { b?: number }", "({ get b() { return 1; }, ...a });", "a spread that may replace an accessor"),
        ("a: symbol", "a;", "a value of type `symbol`"),
        ("a: [number, string?]", "a;", "a tuple with optional or rest elements"),
        ("g: (...a: [number, string]) => void", "g(1, \"a\");", "a rest parameter whose type is a tuple"),
        ("", "const g = (...a: [number, string]) => a; g(1, \"a\");", "a rest parameter whose type is a tuple"),
        (
            "a: number[]",
            "const g = (x: number) => x; g(...a);",
            "a spread argument of any length for a parameter that is not a rest",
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
        ("", "function* g(): Generator<number> { yield 1; }", "a generator"),
    ];
    let wrong: Vec<_> = cases
        .into_iter()
        .map(|(params, body, expected)| (params, body, expected, reasons(params, body)))
        .filter(|(.., expected, found)| found != &[*expected])
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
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
