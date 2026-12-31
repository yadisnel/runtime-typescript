//! The modules of `std/lang/`: they have no errors, join the programs that use a member of theirs, and take
//! the place of each call of it.

use std::collections::HashMap;

use rtc_swc::ast::{CallExpr, Callee, Expr, OptChainBase};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::intern::{Type, well_known};
use rtc_types::ir::Program;
use rtc_types::walk::{Visit, walk_expr, walk_module};
use rtc_types::{File, Linked, check, check_linked, text_of};

const ARRAY: &str = "rt:lang/array.ts";

fn checked(text: &str) -> Program {
    let checked = check(&[File { name: "main.ts", text }]);
    assert_eq!(checked.diagnostics, [], "{text}");
    checked.link().program
}

#[test]
fn a_program_stays_as_it_was_written_until_it_is_linked() {
    let text = "enum Level { Low, High }\nexport const all = [Level.High].map((level) => level + Level.Low);\n";
    let written = check(&[File { name: "main.ts", text }]);
    assert_eq!(names(&written.program), ["main.ts"]);
    assert_eq!(calls(&written.program), [(".".to_owned(), 1, 1)]);
    let as_parsed = format!("{:?}", written.program.module(0).expect("the module").ast);
    assert!(as_parsed.contains("TsEnumDecl"), "{as_parsed}");
    let linked = written.link().program;
    assert!(names(&linked).contains(&ARRAY));
    assert!(!format!("{:?}", linked.module(0).expect("the module").ast).contains("TsEnumDecl"));
}

#[test]
fn the_modules_that_join_a_program_have_what_they_import() {
    let program = checked("export default { fetch: () => new Response(\"\") };\n");
    let names = names(&program);
    let modules = names.iter().filter(|name| name.starts_with("rt:lang/") || name.starts_with("rt:web/"));
    let mut count = 0;
    for name in modules {
        let (folder, _) = name.rsplit_once('/').expect("a folder");
        // The example of a comment imports from the modules of the library, not from its files.
        let code = text_of(name).lines().filter(|line| !line.trim_start().starts_with("* "));
        for (_, rest) in code.filter_map(|line| line.split_once(" from \"")) {
            let (path, _) = rest.split_once('"').expect("the end of the path");
            let imported = match path.strip_prefix("./") {
                Some(file) => format!("{folder}/{file}"),
                None => path.replacen("../", "rt:", 1),
            };
            assert!(names.contains(&imported.as_str()), "{name} imports {path}");
            count += 1;
        }
    }
    assert!(count > 50, "{count}");
}

fn names(program: &Program) -> Vec<&str> {
    program.modules.iter().map(|module| module.name.as_str()).collect()
}

/// The names of the functions that the calls of `main.ts` name, each with its number of arguments and of type
/// arguments; `.` for a member.
fn calls(program: &Program) -> Vec<(String, usize, usize)> {
    struct Calls<'p>(&'p Program, Vec<(String, usize, usize)>);
    impl Calls<'_> {
        fn add(&mut self, callee: &Expr, args: usize, span: rtc_swc::common::Span) {
            let name = match callee {
                Expr::Ident(name) => name.sym.to_string(),
                _ => ".".to_owned(),
            };
            let given = self.0.type_arguments_at(0, span).map_or(0, |given| given.arguments.len());
            self.1.push((name, args, given));
        }
    }
    impl<'a> Visit<'a> for Calls<'_> {
        fn expr(&mut self, expr: &'a Expr) {
            match expr {
                Expr::Call(CallExpr { callee: Callee::Expr(callee), args, span, .. }) => {
                    self.add(callee, args.len(), *span);
                }
                Expr::OptChain(chain) => {
                    if let OptChainBase::Call(call) = &*chain.base {
                        self.add(&call.callee, call.args.len(), call.span);
                    }
                }
                _ => {}
            }
            walk_expr(self, expr);
        }
    }
    let mut found = Calls(program, Vec::new());
    walk_module(&mut found, &program.module(0).expect("main.ts").ast);
    found.1
}

fn call(name: &str, args: usize, given: usize) -> (String, usize, usize) {
    (name.to_owned(), args, given)
}

#[test]
fn the_modules_have_no_errors() {
    let files = [ARRAY, "rt:lang/string.ts", "rt:lang/native.ts"].map(|name| File { name, text: text_of(name) });
    let linked = files.map(|file| {
        let module = parse_file(file.text.as_bytes(), FileKind::Ts).program;
        Linked { file, module, imports: HashMap::from([("./native.ts".to_owned(), 2)]) }
    });
    // The numeric types of `native.ts` are names of the environment.
    let found = check_linked(Vec::from(linked), include_str!("../../rt-project/templates/new/rt-env.d.ts"));
    assert_eq!(found.diagnostics, []);
}

#[test]
fn a_program_has_the_modules_of_the_members_it_calls() {
    let program = checked("export const last = [1, 2].at(-1);\n");
    let kinds = ["native", "math", "symbol"].map(|name| format!("rt:lang/{name}.ts"));
    let last =
        ["intl", "number", "collections", "date", "globals", "iterator"].map(|name| format!("rt:lang/{name}.ts"));
    let own = ["rt:errors.ts".to_owned()];
    let expected = [&kinds[..], &own, &last, &[ARRAY.to_owned(), "main.ts".to_owned()]].concat();
    assert_eq!(names(&program), expected);
    assert_eq!(names(&checked("export const n = [1, 2].length;\n")), ["main.ts"]);
    // It writes the name of a member, of an object of its own.
    let own = "class Own {\n  at(n: number): number {\n    return n;\n  }\n}\nexport const n = new Own().at(1);\n";
    let program = checked(own);
    assert_eq!((names(&program), calls(&program)), (vec!["main.ts"], vec![call(".", 1, 0)]));
}

#[test]
fn a_call_of_a_member_is_a_call_of_its_function_with_the_receiver_first() {
    let text = "export function f(xs: readonly number[], ys?: string[]): void {\n  xs.at(0);\n  (xs.filter)((x) => x > 1);\n  \
                ys?.at(1);\n  ys?.filter((y) => y !== \"\").find((y) => y === \"a\");\n  xs.filter((x) => x === 1).at(0);\n}\n";
    let program = checked(text);
    let expected = [
        call("at", 2, 1),
        call("filter", 2, 2),
        call("at", 2, 1),
        call("find", 2, 2),
        call("filter", 2, 2),
        call("at", 2, 1),
        call("filter", 2, 2),
    ];
    assert_eq!(calls(&program), expected);
}

#[test]
fn a_member_of_a_string_is_found_through_literals_enums_unions_and_constraints() {
    let text = "enum E {\n  A = \"a\",\n}\nexport function f<T extends string>(t: T, e: E, u: \"x\" | \"y\", s: string | null): void {\n  \
                t.trim();\n  e.trim();\n  u.trim();\n  s?.trim();\n  \"z\".trim();\n  String.fromCharCode(1);\n}\n";
    let mut expected = vec![call("trim", 1, 0); 5];
    expected.push(call("fromCharCode", 1, 0));
    assert_eq!(calls(&checked(text)), expected);
}

#[test]
fn a_member_has_a_function_for_the_calls_with_a_function() {
    let text = "export const a = \"a\".replace(\"a\", \"b\");\nexport const b = \"a\".replace(\"a\", () => \"b\");\n";
    let program = checked(text);
    let made = program.instantiations.iter().filter(|made| made.file == 0);
    let called: Vec<&str> = made.map(|made| program.symbols[made.generic].name.as_str()).collect();
    assert_eq!(called, ["replace", "replace$f"]);
}

#[test]
fn a_type_parameter_that_the_call_leaves_out_takes_its_default() {
    let program = checked("export const xs = [\"a\"].filter((x) => x !== \"\");\n");
    let made: Vec<_> = program.instantiations.iter().filter(|made| made.file == 0).collect();
    let [made] = made.as_slice() else { panic!("{made:?}") };
    assert_eq!((made.parameters.join(" "), &*made.arguments), ("T S".to_owned(), &[well_known::STRING; 2][..]));
}

#[test]
fn a_program_with_errors_keeps_its_calls() {
    let checked = check(&[File { name: "main.ts", text: "export const n: string = [1].at(0);\n" }]);
    assert_eq!(checked.diagnostics.len(), 1);
    assert_eq!((names(&checked.program), calls(&checked.program)), (vec!["main.ts"], vec![call(".", 1, 0)]));
}

/// The kinds of receiver that the calls in `body` of a member of `value`, of type `ty`, have a function for.
fn kinds(ty: &str, body: &str) -> Vec<&'static str> {
    struct Spans(Vec<rtc_swc::common::Span>);
    impl<'a> Visit<'a> for Spans {
        fn expr(&mut self, expr: &'a Expr) {
            if let Expr::Call(call) = expr {
                self.0.push(call.span);
            }
            walk_expr(self, expr);
        }
    }
    let program = checked(&format!("export function f(value: {ty}): unknown {{\n  return {body};\n}}\n"));
    let mut spans = Spans(Vec::new());
    walk_module(&mut spans, &program.module(0).expect("main.ts").ast);
    let calls = spans.0.into_iter().flat_map(|span| program.kinds_at(0, span));
    let kind = |receiver| match program.types.get(receiver) {
        Type::Array { element: well_known::UNKNOWN, .. } => "a list",
        Type::Array { .. } => "an array",
        Type::String => "string",
        Type::Number => "number",
        _ => "other",
    };
    calls.map(|call| kind(call.receiver)).collect()
}

#[test]
fn a_call_keeps_what_each_kind_of_receiver_runs() {
    let cases: [(&str, &str, &[&str]); 9] = [
        (
            "string | string[] | { includes(x: string): boolean; own: 1 }",
            "value.includes(\"a\")",
            &["string", "an array"],
        ),
        ("{ includes(x: string): boolean }", "value.includes(\"a\")", &["a list", "string"]),
        ("{ push(x: string): number }", "value.push(\"a\")", &["a list"]),
        ("{ at(i: number): number | undefined }", "value.at(0)", &["a list"]),
        // No array gives a number for every position.
        ("{ at(i: number): number }", "value.at(0)", &[]),
        ("{ find(id: string): string }", "value.find(\"a\")", &[]),
        ("{ slice(from: number): unknown; name: string }", "value.slice(1)", &[]),
        ("{ indexOf: (x: string) => number }", "value.indexOf(\"a\")", &["a list", "string"]),
        ("{ toFixed(digits: number): string }", "value.toFixed(1)", &["number"]),
    ];
    for (ty, body, expected) in cases {
        assert_eq!(kinds(ty, body), expected, "{ty}");
    }
}

#[test]
fn only_a_program_with_a_then_of_its_own_has_the_functions_for_such_objects() {
    let with = [
        "export class Later { then(ok: (value: number) => void): void { ok(1); } }\n",
        "export const later = { then(ok: (value: number) => void): void { ok(1); } };\n",
        "export const later = { then: (ok: (value: number) => void): void => ok(1) };\n",
        "export const later = { get then(): (ok: (value: number) => void) => void { return (ok) => ok(1); } };\n",
        "const then = (ok: (value: number) => void): void => ok(1);\nexport const later = { then };\n",
        "export function late(on: { then?: () => void }): void { on.then = () => {}; }\n",
    ];
    for text in with {
        assert!(checked(text).thenables.is_some(), "{text}");
    }
    let without = [
        "export const next = Promise.resolve(1).then((n) => n + 1);\n",
        "export const text = \"then\";\n",
        "export const thence = { athen: 1, then_: 2 };\n",
    ];
    for text in without {
        assert_eq!(checked(text).thenables, None, "{text}");
    }
}

#[test]
fn the_method_that_gives_an_iterator_is_a_function_for_what_may_be_a_list() {
    const MANY: &str = "number[] | Set<number> | Set<string>";
    let of = |ty: &str| {
        let own = "class Own { [Symbol.iterator](): Iterator<number> { return { next: () => ({ done: true, value: 0 }) }; } }\n";
        let text = format!(
            "{own}export function f(v: {ty}): unknown {{ return v[Symbol.iterator](); }}\nexport const own = new Own();\n"
        );
        let mut found = calls(&checked(&text)).into_iter().map(|(name, ..)| name);
        found.next_back().expect("the call")
    };
    for ty in ["number[]", "[number, string]", "string", "\"ab\"", "number[] | string"] {
        assert_eq!(of(ty), "overList", "{ty}");
    }
    for ty in ["Iterable<number>", "Iterable<number> | string", "number[] | Set<string>", MANY] {
        assert_eq!(of(ty), "iteratorOf", "{ty}");
    }
    for ty in ["Own", "Set<number>", "Map<string, number>"] {
        assert_eq!(of(ty), ".", "{ty}");
    }
}

#[test]
fn a_comment_adds_nothing_to_a_program() {
    let symbols = |text: &str| checked(text).symbols.into_iter().map(|symbol| symbol.name).collect::<Vec<_>>();
    let code = "export const one = 1;\n";
    let used = "export const all = [1].map((n) => n);\n";
    for comment in
        ["// calls fetch and then Response, like Promise\n", "/* [1].map(f) and\n Headers */\n", "// an Error\n"]
    {
        for code in [code, used] {
            assert_eq!(symbols(&format!("{code}{comment}")), symbols(code), "{code}{comment}");
        }
    }
    let after_a_link = "export const link = \"http://a.b\"; export const all = [1].map((n) => n);\n";
    assert!(names(&checked(after_a_link)).contains(&ARRAY), "what follows a `//` in a text is code");
}
