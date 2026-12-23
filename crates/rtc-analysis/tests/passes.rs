//! Purity (008 T014, FR-011), concatenation loops (T015, FR-012) and dead code (T016, FR-010).

use std::collections::BTreeSet;

use rtc_analysis::concat::buffers;
use rtc_analysis::dce::live;
use rtc_analysis::devirt::devirtualize;
use rtc_analysis::model::{FunctionKind, Model};
use rtc_analysis::purity::{Purity, purity};
use rtc_analysis::reach::{Receivers, reach};

mod support;

use support::program;

/// The purity of the function `f` of a program.
fn of(text: &str) -> Purity {
    let program = program(&[("main.tsx", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[(0, "f".to_owned())], Receivers::Types);
    let purities = purity(&model, &found, &devirtualize(&model, &found));
    let id = model.functions.iter().position(|f| f.name == "f").expect("the function");
    purities[&id]
}

#[test]
fn functions_of_their_arguments_are_pure() {
    for text in [
        "export function f(a: number): number { return Math.max(a, 1) + 2; }\n",
        "export function f(xs: number[]): string { return xs.map((x) => x * 2).join(\",\"); }\n",
        "export function f(xs: number[]): number[] { const out = [0]; for (const x of xs) { out.push(x); } return out; }\n",
        "export function f(xs: number[]): number { xs.push(1); return xs.length; }\n",
        "export function f(o: { a: { n: number } }): void { o.a.n = 1; o.a.n++; }\n",
        "const LIMIT = 3;\nexport function f(a: number): boolean { return a > LIMIT; }\n",
        "export function f(a: number): number { let sum = 0; [a].forEach((x) => { sum += x; }); return sum; }\n",
        "class P { constructor(readonly x: number) { this.y = x; } y: number }\nexport function f(a: number): number { return new P(a).y; }\n",
        "function g(xs: number[]): void { xs.pop(); }\nexport function f(): number { const xs = [1]; g(xs); return xs.length; }\n",
        "export function f(a: number, b: number): number { ({ n: a } = { n: b }); return a - b; }\n",
        "export function f([a, b]: [number, number], { c } = { c: 1 }): number { return a + b + c; }\n",
        "export async function f(p: Promise<number>): Promise<number> { return (await p) + 1; }\n",
        "class A { get n(): number { console.log(1); return 1; } }\nexport function f(o: { n: number }): number { return o.n; }\nexport type Unused = A;\n",
        "class A { toString(): string { return \"\"; } }\nexport function f(xs: number[], t: [string, number]): string { return `${xs} ${t}` + 1; }\nexport const a = new A();\n",
        "export function f(): unknown { class A { static n = 1; m(): void {} } function g(): void {} void A; return g; }\n",
        "export function f(o: { a?: number }): unknown { return { ...o }; }\n",
        "export function f(o: { a: number }): unknown { return [Object.freeze(o), Object.values(o), [[1], [2]].flat()]; }\n",
        "export function f(xs: number[]): number { return xs.reduce((a, b) => a + b, 0) + parseInt(\"1\"); }\n",
        "function Row(p: { n: number }): unknown { return <b>{p.n}</b>; }\nexport function f(): unknown { return <Row n={1} />; }\n",
        "export function f(s: string): never { throw new Error(`bad ${s}`); }\n",
        "class E extends Error { constructor() { super(\"e\"); } }\nexport function f(): E { return new E(); }\n",
        "export function f(s: string): string { return [...s].concat([\"a\"]).join() + s; }\n",
        "function id(x: number): number { return x; }\nexport function f(xs: number[]): number[] { return xs.map(id); }\n",
        "function twice(g: (n: number) => number): number { return g(g(1)); }\nfunction on(g: (n: number) => number): number { return twice(g); }\nexport function f(a: number): number { return on((n) => n + a); }\n",
    ] {
        assert_eq!(of(text), Purity::Pure, "{text}");
    }
}

#[test]
fn functions_that_read_what_may_change_only_read() {
    for text in [
        "let count = 0;\nexport function up(): void { count++; }\nexport function f(): number { return count; }\nup();\n",
        "const cache = [1];\nexport function f(): number { return cache.length; }\n",
        "export function f(): number { return Date.now(); }\n",
        "export function f(): boolean { return crypto !== undefined; }\n",
        "export function f(): number { return Math.random(); }\n",
        "export function f(): number { return new Date().getTime(); }\n",
    ] {
        assert_eq!(of(text), Purity::ReadsOnly, "{text}");
    }
}

#[test]
fn functions_that_change_the_outside_are_impure() {
    for text in [
        "let count = 0;\nexport function f(): void { count++; }\n",
        "export function f(): void { console.log(1); }\n",
        "const cache = [1];\nexport function f(): void { cache.push(1); }\n",
        "const cache = { n: 1 };\nexport function f(): void { cache.n = 2; }\n",
        "const cache = { n: 1 };\nexport function f(): void { const own = cache; own.n = 2; }\n",
        "const cache = { n: 1 };\nexport function f(): void { const own = { cache }; own.cache.n++; }\n",
        "const cache = { n: 1 };\nfunction g(o: { n: number }): void { o.n = 1; }\nexport function f(): void { g(cache); }\n",
        "const cache = [{ n: 1 }];\nexport function f(): void { cache.forEach((o) => { o.n = 1; }); }\n",
        "export function f(g: () => number): number { return g(); }\n",
        "export function f(xs: number[], g: (x: number) => number): number[] { return xs.map(g); }\n",
        "declare function send(n: number): void;\nexport function f(): void { send(1); }\n",
        "let n = 0;\nfunction g(): void { n = 1; }\nexport function f(): void { g(); }\n",
        "let n = 0;\nclass A { get v(): number { n++; return n; } }\nexport function f(a: A): number { return a.v; }\nexport const a = new A();\n",
        "class A { toString(): string { console.log(1); return \"\"; } }\nexport function f(a: A): string { return `${a}`; }\nexport const a = new A();\n",
        "const o = { n: 1 };\nexport function f(b: { n: number }): void { [o.n, b.n] = [b.n, o.n]; }\n",
        "const cache = { n: 1 };\nfunction g(o: { c: { n: number } }): void { o.c.n = 1; }\nexport function f(): void { g({ c: cache }); }\n",
        "const cache = { n: 1 };\nclass W { constructor(o: { n: number }) { o.n = 2; } }\nexport function f(): W { return new W(cache); }\n",
        "class A { toString(): string { console.log(1); return \"\"; } }\nexport function f(xs: A[]): string { return xs.join(); }\nexport const a = [new A()];\n",
        "class A { valueOf(): number { console.log(1); return 1; } }\nexport function f(a: A, b: A): boolean { return a < b; }\nexport const a = new A();\n",
        "class E extends Error { override get message(): string { console.log(1); return \"\"; } }\nexport function f(e: Error): string { return `${e}`; }\nexport const e = new E();\n",
        "class A { valueOf(): number { console.log(1); return 1; } }\nexport function f(a: A): number { return +a; }\nexport const a = new A();\n",
        "class A { toString(): string { console.log(1); return \"\"; } }\nexport function f(a: A, s: string): string { s += a; return s; }\nexport const a = new A();\n",
        "function* g(): Generator<number, void, unknown> { console.log(1); yield 1; }\nexport function f(): number { let n = 0; for (const x of g()) { n += x; } return n; }\n",
        "function* g(): Generator<number, void, unknown> { console.log(1); yield 1; }\nexport function f(xs: number[]): number { const [a] = xs; return a ?? g.length; }\n",
        "const cache = { n: 1 };\nexport function f(): void { (cache as { n: number }).n = 2; }\n",
        "const cache = { n: 1 };\nexport function f(): void { (cache.n) = 2; cache!.n = 3; }\n",
        "const cache = { n: 1 };\nexport function f(a = (cache.n = 3)): number { return a; }\n",
        "class A { constructor(readonly n: number, m = console.log(1)) { void m; } }\nexport function f(): A { return new A(1); }\n",
        "export function f(): unknown { class A { static { console.log(1); } } void A; return 1; }\n",
        "const cache = { n: 1 };\nexport function f(): void { void class { static n = (cache.n = 2); static #m = (cache.n = 3); }; }\n",
        "const cache = [2, 1];\nexport function f(): number[] { return cache.sort(); }\n",
        "const cache = [2, 1];\nexport function f(): void { Object.freeze(cache); }\n",
        "const held = { get n(): number { console.log(1); return 1; } };\nexport function f(o: { n: number }): unknown { return { ...o }; }\nf(held);\n",
        "const held = { get n(): number { console.log(1); return 1; } };\nexport function f(o: { n: number }): unknown { return Object.values(o); }\nf(held);\n",
        "const held = { get n(): number { console.log(1); return 1; } };\nexport function f(o: { n: number }): string { return JSON.stringify(o); }\nf(held);\n",
        "const own = { then(done: (n: number) => void): void { console.log(1); done(1); } };\nexport async function f(x: { then(done: (n: number) => void): void }): Promise<unknown> { return await x; }\nvoid f(own);\n",
        "class L { then(ok: (n: number) => void): void { ok(1); } }\nexport function f(): L { return new L(); }\n",
        "export function f(): unknown { return { then(ok: (n: number) => void): void { ok(1); } }; }\n",
        "class D { [Symbol.dispose](): void { console.log(1); } }\nexport function f(): void { using d = new D(); void d; }\n",
        "class D { [Symbol.dispose](): void { console.log(1); } }\nexport function f(): void { for (using d = new D(); ; ) { void d; break; } }\n",
        "function Row(p: { n: number }): unknown { console.log(p.n); return <b>{p.n}</b>; }\nexport function f(): unknown { return <Row n={1} />; }\n",
        "function Row(p: { n: number }): unknown { return <b>{p.n}</b>; }\nconst all = { Row };\nexport function f(): unknown { return <all.Row n={1} />; }\n",
        "export function f(Row: (p: { n: number }) => unknown): unknown { return <Row n={1} />; }\n",
        "export function f(): void { setTimeout(() => {}, 1); }\n",
    ] {
        assert_eq!(of(text), Purity::Impure, "{text}");
    }
}

#[test]
fn a_method_is_as_pure_as_every_method_it_may_call() {
    let text = concat!(
        "abstract class S { abstract m(): number }\nclass A extends S { m(): number { return 1; } }\n",
        "class B extends S { m(): number { console.log(1); return 2; } }\nexport function f(s: S): number { return s.m(); }\nexport const s: S[] = [new A(), new B()];\nconsole.log(s.map((x) => f(x)));\n",
    );
    assert_eq!(of(text), Purity::Impure);
    assert_eq!(of(&text.replace("new A(), new B()", "new A()")), Purity::Pure);
}

/// The variables a loop of `body` builds, with the number of appends of each.
fn built(body: &str) -> Vec<String> {
    let text = format!("export function f(xs: string[], n: number): string {{ {body} }}\n");
    let program = program(&[("main.ts", &text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[(0, "f".to_owned())], Receivers::Types);
    let show = |b: &rtc_analysis::concat::Buffer| format!("{} {}", program.symbols[b.variable].name, b.appends.len());
    let in_main = |b: &&rtc_analysis::concat::Buffer| program.symbols[b.variable].file == 0;
    buffers(&model, &found).values().flatten().filter(in_main).map(show).collect()
}

#[test]
fn a_loop_that_only_appends_builds_in_a_buffer() {
    for (body, expected) in [
        ("let s = \"\"; for (const x of xs) { s += x; } return s;", vec!["s 1"]),
        ("let s = \"\"; for (const x of xs) { s = s + x + \",\"; } return s;", vec!["s 1"]),
        ("let s = \"\"; for (let i = 0; i < n; i++) { s += i; if (i > 1) { s += \"-\"; } } return s;", vec!["s 2"]),
        ("let s = \"\"; let i = 0; while (i < n) { i++; for (const x of xs) { s += x; } } return s;", vec!["s 1"]),
        ("let s = \"\"; let t = \"\"; do { s += \"a\"; t += \"b\"; } while (n > 1); return s + t;", vec!["s 1", "t 1"]),
        ("let s = \"\"; for (const x of xs) { (s += x); } return s;", vec!["s 1"]),
        ("let s = \"\"; while (n > s.length) { for (const x of xs) { s += x; } } return s;", vec!["s 1"]),
    ] {
        assert_eq!(built(body), expected, "{body}");
    }
}

#[test]
fn a_string_the_loop_reads_is_not_built_in_a_buffer() {
    for body in [
        "let s = \"\"; for (const x of xs) { s += x; console.log(s); } return s;",
        "let s = \"\"; for (const x of xs) { s += x + s; } return s;",
        "let s = \"\"; for (const x of xs) { s = x + s; } return s;",
        "let s = \"\"; for (const x of xs) { s = \"\"; s += x; } return s;",
        "let s = \"\"; for (const x of xs) { const t = (s += x); console.log(t); } return s;",
        "let s = \"\"; const g = () => s; for (const x of xs) { s += x; g(); } return s;",
        "let k = 0; for (const x of xs) { k += x.length; } return String(k);",
        "for (const x of xs) { let s = \"\"; s += x; console.log(s); } return \"\";",
        "let s = \"\"; for (const x of xs) { s = s.concat(x); } return s;",
        "let s = \"\"; for (const x of xs) { s = \"a\"; } return s;",
        "let s = \"\"; for (const x of xs) { s += x; const o = { s }; console.log(o); } return s;",
        "let s = \"\"; for (const x of xs) { s = s; } return s;",
        "let s: string | null = null; for (const x of xs) { s ??= x; } return s ?? \"\";",
        "let s = \"\"; [s] = [\"a\"]; return String(s);",
    ] {
        assert_eq!(built(body), Vec::<String>::new(), "{body}");
    }
}

#[test]
fn code_only_a_call_of_another_class_kept_is_gone() {
    let text = concat!(
        "class A { run(): string { return \"kept text\"; } idle(): void {} }\n",
        "class B { run(): string { return helper(); } other = 1 }\nfunction helper(): string { return \"lost text\"; }\n",
        "const unused = { text: \"unused text\" };\nconst used = { text: \"used text\" };\nfunction dead(): number { return 1; }\nclass Dead { run(): void {} }\n",
        "const a = new A();\nconsole.log(a.run(), new B().other, used.text);\nexport { unused, dead, Dead };\n",
    );
    let program = program(&[("main.ts", text)]);
    let model = Model::new(&program);
    let found = reach(&model, &[], Receivers::Types);
    let live = live(&model, &[], &devirtualize(&model, &found));
    let functions: BTreeSet<String> = live
        .functions
        .iter()
        .map(|id| {
            let f = &model.functions[*id];
            let class = f.class.map(|c| program.classes[c].name.clone()).unwrap_or_default();
            if f.kind == FunctionKind::Constructor { format!("new {class}") } else { format!("{class}.{}", f.name) }
        })
        .collect();
    let expected = [".main.ts", "A.run", "new A", "new B"].map(str::to_owned);
    assert_eq!(functions, BTreeSet::from(expected));
    let strings: Vec<&str> = live.strings.iter().map(String::as_str).collect();
    assert_eq!(strings, ["kept text", "used text"]);
    let named =
        |ids: &BTreeSet<usize>| ids.iter().map(|c| program.classes[*c].name.as_str()).collect::<Vec<_>>().join(" ");
    assert_eq!((named(&live.classes), named(&live.instantiated)), ("A B".to_owned(), "A B".to_owned()));
    let bindings: BTreeSet<&str> = live.bindings.iter().map(|b| program.symbols[*b].name.as_str()).collect();
    assert_eq!(bindings, BTreeSet::from(["A", "B", "a", "used"]));
}
