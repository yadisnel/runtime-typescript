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
        (
            "a: { n: number }",
            "const o = { n: 1 }; const b: { n: number | string } = o; b.n = \"x\";",
            "a write of str where a f64 is kept",
        ),
        ("a: { b?: number }", "({ get b() { return 1; }, ...a });", "a spread that may replace an accessor"),
        (
            "a: { b: number; c: number }, k: \"b\" | \"c\"",
            "const { [k]: one, ...rest } = a; one; rest;",
            "a key of several names beside the rest of an object",
        ),
        ("a: { n: number }[]", "for (using o of a) { o.n; }", "a `using` of a value without `[Symbol.dispose]`"),
        ("a: symbol, b: object", "a in b;", "a symbol that only runs tell on the left of `in`"),
        ("g: (...a: [number] | [string, string]) => void", "g(1);", "this type of a rest parameter"),
        (
            "",
            "class Box<T> { of?: T } const box: typeof Box = Box; new box<string>();",
            "a `new` of a generic class that is a value",
        ),
        ("g: (n: number) => void", "g.length;", "the `length` of a function that is not named here"),
        (
            "",
            "class A { static n = 1; static m(): number { return this.n; } } class B {} A.m.call(B);",
            "a class without this static method as its receiver",
        ),
        ("n: number", "enum E { A = 0 / 0 } E[n];", "the names of an enum with a `NaN`"),
        ("a: string", "a & a;", "`&` on these values"),
        ("g: <T>(t: T) => T", "g;", "a generic function as a value"),
        ("", "const o = { m<T>(t: T): T { return t; } }; o.m(1);", "a generic function as a value"),
    ];
    assert_reasons(&cases);
}

#[test]
fn a_list_without_a_rule_is_named() {
    let cases = [
        (
            "a: number[]",
            "const o: { join: () => string } = a; const j = o.join; j;",
            "the member `join` of an object that may be a list",
        ),
        (
            "a: number[]",
            "const i: Iterable<number> = a; const own = i[Symbol.iterator]; void own;",
            "a member of an `Iterable` that may be a list",
        ),
        ("a: number[]", "const i: Iterable<number> = a; `${i}`;", "the primitive of an `Iterable` that may be a list"),
        (
            "a: number[]",
            "const i: Iterable<number> = a; Object.keys(i);",
            "the properties of an `Iterable` that may be a list",
        ),
        ("p: [number, number]", "const a: number[] = p;", "a tuple as an array that can be written"),
        (
            "p: [number, number], c: boolean",
            "const a: number[] = c ? p : [];",
            "a tuple as an array that can be written",
        ),
    ];
    assert_reasons(&cases);
}

#[test]
fn every_place_of_a_decorator_is_lowered() {
    let text = "function note(_: unknown, _context: unknown): void {}\n\
        @note class A { @note n = 1; @note m(): void {} @note accessor a = 1; @note get g(): number { return 1; } }\n\
        class B { @note #n = 1; @note #m(): void {} }\nexport function f(): void { @note class C {} new C(); }\n";
    let found: Vec<String> = lowered(text, Options::default()).unsupported.into_iter().map(|u| u.what).collect();
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_generic_decorator_that_a_variable_holds_is_named() {
    let text = "const made = (label: string) => <T>(value: T, _context: unknown): void => { label.concat(typeof value); };\n\
        const held = made(\"x\");\n@held class A {}\nexport function f(): A { return new A(); }\n";
    let found: Vec<String> = lowered(text, Options::default()).unsupported.into_iter().map(|u| u.what).collect();
    assert!(found.iter().any(|what| what == "a generic function as a value"), "{found:?}");
}

#[test]
fn a_module_as_a_value_is_named() {
    for body in ["const { n } = main; n;", "const held = { main }; held;", "const held = main; held;"] {
        let text =
            format!("import * as main from \"./main\";\nexport const n = 1;\nexport function f(): void {{ {body} }}\n");
        let found: Vec<String> = lowered(&text, Options::default()).unsupported.into_iter().map(|u| u.what).collect();
        assert_eq!(found, ["a module as a value"], "{body}");
    }
}

#[test]
fn a_class_without_a_rule_is_named() {
    let cases = [
        ("const a = [1] instanceof SharedArrayBuffer;", "an `instanceof` of this value"),
        ("new SharedArrayBuffer(8);", "the global `SharedArrayBuffer`"),
        ("class List extends Array<number> {}\nnew List().length;", "a class that extends this value"),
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
fn a_function_that_nothing_uses_is_left_out() {
    let text = "function helper(): number {\n  return 1;\n}\nexport function good(): number {\n  function unused(): number {\n    return helper();\n  }\n  function* steps(): Generator<number> {\n    yield helper();\n  }\n  return 2;\n}\n";
    let lowered = lowered(text, Options::default());
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let functions = lowered.program.modules.iter().flat_map(|module| &module.functions);
    let names: Vec<&str> = functions.map(|f| f.name.as_str()).filter(|name| name.starts_with("main.ts")).collect();
    assert_eq!(names, ["main.ts#good", "main.ts#@init"]);
}

#[test]
fn only_the_function_with_the_construct_is_left_out() {
    let text = "export function bad(): void {\n  const inner = () => 1;\n  inner();\n  new SharedArrayBuffer(8);\n}\nexport function good(): number {\n  return 1;\n}\n";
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
        let lowered = lowered(text, Options { release, ..Options::default() });
        let printed = rtc_ir::printer::print(&lowered.program.modules[0]);
        assert_eq!(printed.contains("breakpoint"), traps, "{printed}");
    }
}

#[test]
fn a_class_with_a_method_without_a_rule_is_told_wherever_it_is_used() {
    let text = "
type Two = (...all: [number] | [string, string]) => void;
class Base { first(): number { return 1; } second(two?: Two): number { return two === undefined ? 1 : 2; } }
class Other extends Base { override first(): number { return 2; } override second(): number { return 3; } }
export function f(n: number): Base { return n > 0 ? new Base() : new Other(); }
export function bad(base: Base): number { return base.first() + base.second(); }
export function good(base: Base): number { return base.first(); }
";
    let reasons: Vec<String> = lowered(text, Options::default()).unsupported.into_iter().map(|u| u.what).collect();
    assert!(!reasons.is_empty());
    assert!(reasons.iter().all(|what| what == "this type of a rest parameter"), "{reasons:?}");
}

/// What has no rule in the program `text`.
fn reasons_of(text: &str) -> Vec<String> {
    lowered(text, Options::default()).unsupported.into_iter().map(|u| u.what).collect()
}

/// Checks what has no rule when each of `programs` follows a function that takes a tuple as a `readonly` array.
fn assert_reasons_after_a_copy(programs: &[(&str, Option<&str>)]) {
    let read = concat!(
        "function joined(list: readonly (string | number)[]): string { return list.join(); }\n",
        "export function f(p: [string, number]): string { return joined(p); }\n",
    );
    let found = programs.iter().map(|(more, expected)| {
        let mut found = reasons_of(&format!("{read}{more}\n"));
        // Without the modules of the library, which a program that `rt check` refuses does not get.
        found.retain(|what| what != "the method `join` of an array");
        found.dedup();
        (more, expected, found)
    });
    let wrong: Vec<_> = found.filter(|(_, expected, found)| found != &Vec::from_iter(**expected)).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_tuple_is_no_array_when_one_like_it_is_written() {
    let reason = "a tuple as an array, since line 3 of main.ts writes into a tuple of this type";
    let cases = [
        ("", false),
        ("export function good(p: [number, string]) { p[0] = 1; }", false),
        ("export function good(p: [string, number, number]) { p[0] = \"a\"; }", false),
        ("export function good(p: number[]) { p[0] = 1; }", false),
        (
            concat!(
                "function add(...to: (string | number)[]): void { to.push(1); }\n",
                "export function good(p: [string, number]) { add(...p); }",
            ),
            false,
        ),
        ("export function good(p: [string, number]) { p[1] = 1; }", true),
        ("export function good(p: [string, number]) { p[1]++; }", true),
        ("export function good(p: [unknown, unknown]) { p[1] = 1; }", true),
        ("export function good(p: [string, number]) { [p[0], p[1]] = [\"a\", 1]; }", true),
        ("export function good(p: [string, number]) { for (p[1] of [1, 2]) { p; } }", true),
        ("export function good(p: { q: [string, number] }) { p.q[1] = 1; }", true),
        ("export function good(p: [string, number]) { p.reverse(); }", true),
        ("export function good(p: [string, number]) { p.sort(); }", true),
        ("export function good(p: [string, number]) { p.fill(\"a\", 0, 1); }", true),
        ("export function good(p: [string, number]) { p.copyWithin(0, 1); }", true),
    ];
    assert_reasons_after_a_copy(&cases.map(|(more, is_told)| (more, is_told.then_some(reason))));
}

#[test]
fn a_tuple_is_no_array_that_can_be_written() {
    let cases = [
        "export function good(p: [string, number]) { const q: (string | number)[] = p; return q; }",
        concat!(
            "function add(to: string): void; function add(to: (string | number)[]): void;\n",
            "function add(to: string | (string | number)[]): void { if (typeof to !== \"string\") { to.push(1); } }\n",
            "export function good(p: [string, number]) { add(p); }",
        ),
        concat!(
            "function add<T>(to: T[], value: T): void { to.push(value); }\n",
            "export function good(p: [string, number]) { add<string | number>(p, 1); }",
        ),
        concat!(
            "function add<T extends (string | number)[]>(to: T): void { const list: (string | number)[] = to; list.push(1); }\n",
            "export function good(p: [string, number]) { add(p); }",
        ),
        "export function good(p: { q: [string, number] }) { const s: { q: (string | number)[] } = p; return s.q.length; }",
        concat!(
            "function add<T extends (string | number)[]>(to: T): void { const list: (string | number)[] = to; list.push(1); }\n",
            "function pass<U extends (string | number)[]>(to: U): void { add<U>(to); }\n",
            "export function good(p: [string, number]) { pass(p); }",
        ),
        concat!(
            "class Box<T extends (string | number)[]> {\n  constructor(readonly to: T) {}\n",
            "  add(): void { const list: (string | number)[] = this.to; list.push(1); }\n}\n",
            "export function good(p: [string, number]) { const box: Box<[string, number]> = new Box(p); box.add(); }",
        ),
    ];
    assert_reasons_after_a_copy(&cases.map(|more| (more, Some("a tuple as an array that can be written"))));
}

#[test]
fn a_tuple_may_be_what_a_type_parameter_stands_for() {
    let cases = [
        concat!(
            "interface Options<A extends (string | number)[]> { key?: (...args: A) => string }\n",
            "function kept<A extends (string | number)[]>(f: (...args: A) => void, options: Options<A>): string {\n",
            "  return f === undefined ? \"\" : typeof options.key;\n}\n",
            "export function good(f: (a: string, b: number) => void) { return kept(f, {}); }",
        ),
        concat!(
            "type Keyed<A extends (string | number)[]> = { key?: (...args: A) => string };\n",
            "function kept<A extends (string | number)[]>(f: (...args: A) => void, options: Keyed<A>): string {\n",
            "  return f === undefined ? \"\" : typeof options.key;\n}\n",
            "export function good(f: (a: string, b: number) => void) { return kept(f, {}); }",
        ),
    ];
    assert_reasons_after_a_copy(&cases.map(|more| (more, None)));
}
