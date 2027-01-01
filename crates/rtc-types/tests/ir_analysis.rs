//! What the typed IR tells the analysis beyond the types of the expressions: the declaration order of the
//! properties, the type the context expects of a literal, the type arguments of each call, methods included, where a
//! class is declared, the symbols a module exports, and a walk that reaches every expression.

use rtc_swc::ast::Expr;
use rtc_swc::common::Spanned;
use rtc_types::intern::{TypeId, well_known};
use rtc_types::ir::{Callee, Program};
use rtc_types::walk::{Visit, walk_expr, walk_function, walk_module};
use rtc_types::{File, check};

#[derive(Default)]
struct Walk<'a> {
    exprs: Vec<&'a Expr>,
}

impl<'a> Visit<'a> for Walk<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        self.exprs.push(expr);
        walk_expr(self, expr);
    }
}

/// The types of the functions of a program that implement overloads.
struct Bodies<'a>(&'a Program, Vec<String>);

impl<'a> Visit<'a> for Bodies<'_> {
    fn function(&mut self, function: &'a rtc_swc::ast::Function) {
        let ty = self.0.implementation_at(0, function.span);
        self.1.extend(ty.map(|ty| self.0.types.display(ty)));
        walk_function(self, function);
    }
}

fn exprs(program: &Program, file: usize) -> Vec<&Expr> {
    let mut walk = Walk::default();
    walk_module(&mut walk, &program.module(file).expect("the module").ast);
    walk.exprs
}

fn one(text: &str) -> Program {
    let checked = check(&[File { name: "main.ts", text }]).link();
    assert_eq!(checked.diagnostics, [], "{text}");
    checked.program
}

fn symbol(program: &Program, name: &str) -> TypeId {
    program.symbols.iter().find(|s| s.name == name).expect("the symbol").ty
}

fn order(program: &Program, name: &str) -> Vec<String> {
    program.types.declared_properties(symbol(program, name)).into_iter().map(|p| p.name).collect()
}

#[test]
fn an_object_type_keeps_the_order_of_its_declaration() {
    let program = one(concat!(
        "interface Point { y: number; x: number }\n",
        "interface Labeled extends Point { label: string; a?: number }\n",
        "interface Merged { z: number }\ninterface Merged { b: number }\n",
        "declare const point: Point;\ndeclare const labeled: Labeled;\ndeclare const merged: Merged;\n",
        "declare const both: { q: number } & { c: number };\n",
        "declare const picked: Omit<Labeled, \"x\">;\ndeclare const partial: Partial<Point>;\n",
        "interface Box<T> { value: T; at: number }\ndeclare const box: Box<string>;\n",
        "const literal = { ...point, k: 1, d: 2 };\n",
        "export { labeled, merged, both, picked, partial, box, literal };\n",
    ));
    assert_eq!(order(&program, "point"), ["y", "x"]);
    assert_eq!(order(&program, "labeled"), ["y", "x", "label", "a"]);
    assert_eq!(order(&program, "merged"), ["z", "b"]);
    assert_eq!(order(&program, "both"), ["q", "c"]);
    assert_eq!(order(&program, "picked"), ["y", "label", "a"]);
    assert_eq!(order(&program, "partial"), ["y", "x"]);
    assert_eq!(order(&program, "literal"), ["y", "x", "k", "d"]);
    let mut program = program;
    let expanded = program.types.expand(symbol(&program, "box"));
    let names: Vec<String> = program.types.declared_properties(expanded).into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["value", "at"]);
    assert!(program.types.declared_properties(well_known::NUMBER).is_empty());
    let console = program.types.intern(rtc_types::intern::Type::Object {
        properties: vec![rtc_types::intern::Property::new("never declared", well_known::NUMBER)],
        calls: Vec::new(),
    });
    assert_eq!(program.types.declared_properties(console).len(), 1);
}

#[test]
fn a_class_keeps_the_order_of_its_fields_after_its_base() {
    let program = one(concat!(
        "class Base { z = 1; b = 2 }\n",
        "class Derived extends Base { y = \"\"; a = true }\n",
        "export { Derived };\n",
    ));
    let derived = program.classes.iter().find(|c| c.name == "Derived").expect("the class");
    let written = program.types.declared_properties(derived.instance).into_iter().map(|p| p.name);
    let names: Vec<String> = written.filter(|name| !rtc_types::intern::is_signature_key(name)).collect();
    assert_eq!(names, ["z", "b", "y", "a"]);
    assert_eq!((derived.file, derived.decl.hi.0 - derived.decl.lo.0), (0, 7));
}

#[test]
fn a_literal_has_the_type_its_context_expects() {
    let program = one(concat!(
        "interface Item { id: number; weight?: number }\n",
        "const item: Item = { id: 1 };\nconst free = { id: 2 };\nexport { item, free };\n",
    ));
    let types: Vec<Option<TypeId>> = exprs(&program, 0)
        .into_iter()
        .filter(|e| matches!(e, Expr::Object(_)))
        .map(|e| program.type_of(0, e))
        .collect();
    assert_eq!(types, [Some(symbol(&program, "item")), Some(symbol(&program, "free"))]);
}

#[test]
fn calls_of_generic_methods_and_overloads_keep_their_type_arguments() {
    let program = one(concat!(
        "class Box<T> {\n  constructor(readonly value: T) {}\n  map<U>(f: (v: T) => U): Box<U> { return new Box(f(this.value)); }\n}\n",
        "class Named extends Box<string> {}\n",
        "function pick<A>(a: A): A;\nfunction pick<A, B>(a: A, b: B): B;\n",
        "function pick(a: unknown, b?: unknown): unknown { return b ?? a; }\n",
        "const box = new Box(1).map<string>((v) => String(v));\nconst two = pick(true, \"b\");\nexport { box, two, Named };\n",
    ));
    let generic = (0..u32::MAX).find(|g| program.types.generic_name(*g) == "Box").expect("the class");
    assert!(program.types.mentions_param(program.types.generic_body(generic)));
    let mut found = Vec::new();
    for expr in exprs(&program, 0) {
        if let Some(arguments) = program.type_arguments_at(0, expr.span()) {
            let shown: Vec<String> = arguments.arguments.iter().map(|a| program.types.display(*a)).collect();
            found.push(format!("{}={}", arguments.parameters.join(","), shown.join(",")));
        }
    }
    found.sort();
    assert_eq!(found, ["A,B=boolean,string", "T=U", "T=number", "T=number", "T=string", "U=string"]);
}

#[test]
fn the_implementation_of_overloads_keeps_the_type_it_has_by_itself() {
    let program = one(concat!(
        "export default function pick(a: string): string;\nexport default function pick(a: number): number;\n",
        "export default function pick(a: string | number): string | number { return a; }\n",
        "function only(a: string): void;\nfunction only(a: unknown): void {}\nfunction plain(a: string): void {}\n",
        "class Box {\n  constructor(a: string);\n  constructor(a: number, b: number);\n",
        "  constructor(readonly a: string | number, b?: number) {}\n",
        "  get(): string;\n  get(n: number): number;\n  get(n?: number): string | number { return n ?? \"\"; }\n",
        "  static of(n: 1): 1;\n  static of(n: 2): 2;\n  static of(n: 1 | 2): 1 | 2 { return n; }\n",
        "  #own(a: string): string;\n  #own(a: number): number;\n",
        "  #own(a: string | number): string | number { return a; }\n  use() { return this.#own(1) + this.get(2); }\n}\n",
        "export const all = [pick(1).toFixed(), pick(\"\").length, new Box(1, 2).get().length, new Box(\"\").get(1).toFixed(),\n",
        "  Box.of(1), only, plain];\n",
    ));
    let mut found = Bodies(&program, Vec::new());
    walk_module(&mut found, &program.module(0).expect("the module").ast);
    let expected = [
        "(a: string | number) => string | number",
        "(a: unknown) => void",
        "(n?: number) => string | number",
        "(n: 1 | 2) => 1 | 2",
        "(a: string | number) => string | number",
    ];
    assert_eq!(found.1, expected);
    let class = program.classes.iter().find(|class| class.name == "Box").expect("the class");
    let counts: Vec<usize> = class.overloads.iter().map(|call| call.params.len()).collect();
    assert_eq!((counts, class.construct.params.len()), (vec![1, 2], 2));
}

#[test]
fn generic_functions_given_as_values_keep_their_type_arguments() {
    let program = one(concat!(
        "function same<T>(value: T): T { return value; }\n",
        "function second<A, B>(first: A, other: B): B { return other; }\n",
        "function mapped<T, U>(values: readonly T[], change: (value: T) => U): U[] { return values.map(change); }\n",
        "function tools(): void {}\ntools.same = same;\n",
        "export const all = [[1].map(same), [\"a\"].map(second), mapped([true], tools.same)];\n",
        "export const kept: (value: 1) => number = same;\nexport const each = [1, 2].reduce(second);\n",
    ));
    let mut found = Vec::new();
    for expr in exprs(&program, 0).into_iter().filter(|e| matches!(e, Expr::Ident(_) | Expr::Member(_))) {
        if let Some(given) = program.type_arguments_at(0, expr.span()) {
            let shown: Vec<String> = given.arguments.iter().map(|a| program.types.display(*a)).collect();
            found.push(format!("{}={}", given.parameters.join(","), shown.join(",")));
        }
    }
    found.sort();
    assert_eq!(found, ["A,B=number,number", "A,B=string,number", "T=boolean", "T=number", "T=number"]);
}

#[test]
fn calls_of_array_methods_give_the_functions_of_std_lang_their_type_arguments() {
    let program = one(concat!(
        "const n = [1, 2];\nconst r: readonly string[] = [\"a\"];\nconst nested = [[1]];\n",
        "const isOne = (v: number): v is 1 => v === 1;\n",
        "export const all = [n.map((v) => `${v}`), r.flatMap((v) => [v.length]), n.reduce((a, b) => a + b),\n",
        "  n.reduce((a, b) => a + b, 0), n.reduce((a, b) => a + b, \"\"), n.concat(3),\n",
        "  n.filter(isOne), n.filter((v) => v > 1),\n",
        "  nested.flat(), nested.map((row) => row.map((v) => v > 1))];\n",
    ));
    let mut found = Vec::new();
    for expr in exprs(&program, 0) {
        let Expr::Call(call) = expr else { continue };
        let overload = match program.callee_of(0, call) {
            Some(Callee::Overload(index)) => format!("#{index}"),
            _ => String::new(),
        };
        let given = program.type_arguments_at(0, call.span).map_or(String::new(), |given| {
            let shown: Vec<String> = given.arguments.iter().map(|a| program.types.display(*a)).collect();
            format!("{}={}", given.parameters.join(","), shown.join(","))
        });
        found.push(format!("{overload}{given}"));
    }
    found.sort();
    let expected = [
        "T,Made=number[],number",
        "T,S=number,1",
        "T,S=number,number",
        "T,U=number,boolean",
        "T,U=number,number",
        "T,U=number,string",
        "T,U=number,string",
        "T,U=number[],boolean[]",
        "T,U=string,number",
        "T=number",
        "T=number",
    ];
    assert_eq!(found, expected);
}

#[test]
fn modules_tell_the_symbols_they_export() {
    let checked = check(&[
        File {
            name: "z.ts",
            text: "export const base = 1;\nexport interface Shape { a: number }\nexport default 3;\n",
        },
        File { name: "a.ts", text: "export * from \"./z\";\nexport * from \"./b\";\n" },
        File { name: "b.ts", text: "export * from \"./a\";\nexport * as inner from \"./a\";\n" },
        File { name: "main.ts", text: "import * as b from \"./b\";\nexport const out = b.base + b.inner.base;\n" },
    ]);
    assert_eq!(checked.diagnostics, []);
    let program = checked.program;
    let base = program.symbols.iter().position(|s| s.name == "base").expect("base");
    let exports = &program.module(2).expect("b").export_symbols;
    assert_eq!(exports[0], ("base".to_owned(), base));
    assert_eq!(program.symbols[exports[1].1].namespace, Some(1));
    assert_eq!(program.module(0).expect("z").export_symbols.len(), 2);
    let star = program.symbols.iter().find(|s| s.name == "b").expect("the namespace");
    assert_eq!(star.namespace, Some(2));
}

#[test]
fn a_walk_reaches_the_expressions_of_jsx_and_of_assignment_targets() {
    let text = concat!(
        "const view = (n: number) => <div id={`${n + 1}`} title=\"t\" {...{ a: n + 2 }} x=<b>{n + 3}</b> y=<>{n + 4}</>>",
        "text {n + 5}{/* none */}<i>{n + 6}</i><>{n + 7}</>{...[n + 8]}</div>;\n",
        "let a = 0;\nlet o = { p: 0 };\n",
        "[a = 1 + 9] = [1];\n({ [`${1 + 10}`]: a, p: a = 1 + 11, ...o } = o);\n",
        "(o).p = 1;\n(a) = 1 + 12;\n(o!.p) = 2;\n(a as number) = 3;\n(a!) = 4;\n(a satisfies number) = 5;\n",
    );
    let program = check(&[File { name: "main.tsx", text }]).program;
    let sums = exprs(&program, 0).into_iter().filter(|e| matches!(e, Expr::Bin(_))).count();
    assert_eq!(sums, 12);
}

#[test]
fn an_accessor_field_has_its_type_and_its_value_checked() {
    let text = concat!(
        "class Gauge { accessor level = 1; accessor name: string = 2; static accessor made = \"\"; accessor #hidden = true;\n",
        "  read(): boolean { return this.#hidden; } }\n",
        "const gauge = new Gauge();\ngauge.level = \"high\";\nexport const n: number = gauge.level + Gauge.made.length;\n",
    );
    let checked = check(&[File { name: "main.ts", text }]);
    let found: Vec<(&str, &str)> =
        checked.diagnostics.iter().map(|d| (d.code, &text[d.start as usize..d.end as usize])).collect();
    assert_eq!(found, [("type::not-assignable", "name"), ("type::not-assignable", "gauge.level")]);
}

#[test]
fn an_inherited_constructor_takes_the_arguments_of_the_extends_clause() {
    let text = concat!(
        "class Base<K> { constructor(readonly key: K) {} }\nclass Named extends Base<string> {}\n",
        "export const good = new Named(\"a\");\nexport const wrong = new Named(1);\n",
    );
    let checked = check(&[File { name: "main.ts", text }]);
    let found: Vec<&str> = checked.diagnostics.iter().map(|d| &text[d.start as usize..d.end as usize]).collect();
    assert_eq!(found, ["1"]);
}

#[test]
fn a_class_of_the_library_gives_its_constructor_to_the_class_that_extends_it() {
    let text = "class Broken extends Error {}\nexport const e = new Broken(\"text\", { cause: new TypeError() });\n";
    assert_eq!(check(&[File { name: "main.ts", text }]).diagnostics, []);
}

#[test]
fn the_cause_of_an_error_is_any_value_and_nothing_is_known_of_it() {
    let text = "export function out(e: Error): Error {\n  try {\n    throw e;\n  } catch (inner) {\n    \
                return new AggregateError([e], \"out\", { cause: inner });\n  }\n}\n\
                export const all = [new Error(\"a\", { cause: 5 }), new TypeError(\"b\", { cause: () => 1 })];\n";
    assert_eq!(check(&[File { name: "main.ts", text }]).diagnostics, []);
    let text = "export function told(e: Error): unknown {\n  return e.cause?.message;\n}\n";
    let found: Vec<(&str, u32)> =
        check(&[File { name: "main.ts", text }]).diagnostics.iter().map(|d| (d.code, d.official)).collect();
    assert_eq!(found, [("type::no-property", 0)]);
}

#[test]
fn the_module_of_the_error_classes_has_no_errors_and_joins_the_programs_that_use_one() {
    assert_eq!(check(&[File { name: "errors.ts", text: rtc_types::text_of("rt:errors.ts") }]).diagnostics, []);
    let modules = |text| check(&[File { name: "main.ts", text }]).program.modules.len();
    assert_eq!(modules("export const e = Error(\"called\");\n"), 2);
    assert_eq!(modules("export function f(e: Error): string { return e.message; }\n"), 1);
    assert_eq!(modules("export class Error {}\nexport const e = new Error();\n"), 1);
}

#[test]
fn a_class_that_extends_an_error_of_the_library_has_its_members() {
    let text = concat!(
        "class Broken extends TypeError { constructor(readonly status: number) { super(\"text\"); this.name = \"Broken\"; } }\n",
        "const e = new Broken(1);\nexport const all: [string, string, number] = [e.name, e.message, e.status];\n",
        "export const stack: string | undefined = e.stack;\nexport const wrong: number = e.message;\ne.other;\n",
    );
    let checked = check(&[File { name: "main.ts", text }]);
    let found: Vec<&str> = checked.diagnostics.iter().map(|d| &text[d.start as usize..d.end as usize]).collect();
    assert_eq!(found, ["wrong", "other"]);
    let own = "class Error {}\nclass Broken extends Error {}\nnew Broken().message;\n";
    assert_eq!(check(&[File { name: "main.ts", text: own }]).diagnostics.len(), 1);
}

#[test]
fn a_target_with_an_assertion_is_checked_and_has_its_reference() {
    let text = concat!(
        "let v: number | string = 1;\n(v as number) = 2;\n(v!) = 3;\nv! = 4;\n(v as number) = \"text\";\n",
        "const fixed = 1;\n(fixed as number) = 2;\nexport { v };\n",
    );
    let checked = check(&[File { name: "main.ts", text }]);
    let found: Vec<&str> = checked.diagnostics.iter().map(|d| &text[d.start as usize..d.end as usize]).collect();
    assert_eq!(found, ["(v as number)", "fixed"]);
}

#[test]
fn the_functions_and_constants_of_math_are_known() {
    let program =
        one("export const n = Math.trunc(Math.hypot(1, 2, 3)) + Math.atan2(1, 2) + Math.imul(3, 4) + Math.E;\n");
    assert_eq!(symbol(&program, "n"), well_known::NUMBER);
}

#[test]
fn the_executor_of_a_promise_has_its_parameters_typed() {
    let text = concat!(
        "export const a = new Promise((resolve) => resolve(1));\n",
        "export const b = new Promise<number>((resolve, reject) => { resolve(\"x\"); reject(new Error(\"y\")); });\n",
        "class Own { constructor(readonly f: (n: number) => number) {} }\nexport const c = new Own((n) => n);\n",
    );
    let checked = check(&[File { name: "main.ts", text }]);
    let found: Vec<&str> = checked.diagnostics.iter().map(|d| &text[d.start as usize..d.end as usize]).collect();
    assert_eq!(found, ["\"x\""]);
}

#[test]
fn arithmetic_on_bigints_is_a_bigint() {
    let program = one("export const p = 2n * 3n;\nexport const n = -(p ** 2n - 1n);\nexport const q = 7 % 2;\n");
    assert_eq!(symbol(&program, "p"), well_known::BIGINT);
    assert_eq!(symbol(&program, "n"), well_known::BIGINT);
    assert_eq!(symbol(&program, "q"), well_known::NUMBER);
}
