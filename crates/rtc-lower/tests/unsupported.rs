//! What the lowering says about a construct without a rule, and what it leaves out: the function that holds it, with the
//! functions written inside it, and nothing else.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::verify::verify;
use rtc_lower::{Lowered, Options, lower};
use rtc_types::{File, check};

fn lowered(text: &str, options: Options) -> Lowered {
    let files = [File { name: "main.ts", text }];
    let program = check(&files).program;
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
        ("", "for (const x of \"ab\") { x; }", "a `for…of` over this value"),
        ("a: number[]", "a.map((n) => n);", "the method `map` of an array"),
        ("a: number[]", "a.length = 0;", "a write of `length`"),
        ("a: [number]", "const [x, ...y] = a;", "an array pattern on this value"),
        ("a: number[]", "const b: (number | string)[] = a;", "a conversion from array<f64> to array<union<0>>"),
        (
            "a: { n: number }",
            "const o = { n: 1 }; const b: { n: number | string } = o; b.n = \"x\";",
            "a write of str where a f64 is kept",
        ),
        ("a: { get: () => number }", "({ get b() { return 1; } });", "an accessor of an object"),
        ("g: () => void, h: () => void", "g === h;", "the equality of values of type closure<() -> void>"),
        ("a: symbol", "a;", "a value of type `symbol`"),
        ("a: [number, string?]", "a;", "a tuple with optional or rest elements"),
        ("g: (...a: [number, string]) => void", "g(1, \"a\");", "a rest parameter whose type is a tuple"),
        ("", "const g = (...a: [number, string]) => a; g(1, \"a\");", "a rest parameter whose type is a tuple"),
        (
            "...a: number[]",
            "const g = (x: number) => x; const t: [number] = [1]; g(...t);",
            "a spread argument for a parameter that is not a rest",
        ),
        ("", "enum E { A }", "this kind of declaration"),
        ("s: string", "s.length;", "a member of a value of type str"),
        ("s: string", "s.trim();", "a member of a value of type str"),
        ("", "/a/;", "this kind of literal"),
        ("", "String(1);", "the global `String`"),
        ("a: bigint", "a + a;", "`+` on these values"),
        ("a: bigint", "-a;", "`-` on this value"),
        ("a: bigint", "a < a;", "`<` on these values"),
        ("a: bigint", "a === a;", "the equality of values of type bigint"),
        ("a: bigint", "a ? 1 : 2;", "the truth of a value of type bigint"),
        ("a: bigint", "`${a}`;", "the text of a value of type bigint"),
        ("a: string", "a & a;", "`&` on these values"),
        ("g: <T>(t: T) => T", "g;", "a generic function as a value"),
        ("", "async function g() {}", "an `async` function or a generator"),
        ("", "(async () => 1);", "an `async` function or a generator"),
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
        ("class A { async m(): Promise<void> {} }\nnew A().m();", "an `async` function or a generator"),
        ("class A { n = 1; }\nconst a = [1] instanceof Array;", "an `instanceof` of this value"),
        ("new Date();", "the global `Date`"),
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
