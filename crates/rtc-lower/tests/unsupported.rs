//! What the lowering says about a construct without a rule, and what it leaves out: the function that holds it, with the
//! functions written inside it, and nothing else.

use rtc_ir::verify::verify;
use rtc_lower::{Lowered, Options, lower};
use rtc_types::{File, check};

fn lowered(text: &str, options: Options) -> Lowered {
    let files = [File { name: "main.ts", text }];
    lower(&check(&files).program, &files, options)
}

/// What has no rule in a function whose body is `body`.
fn reasons(params: &str, body: &str) -> Vec<String> {
    let lowered = lowered(&format!("export function f({params}) {{\n{body}\n}}\n"), Options::default());
    lowered.unsupported.into_iter().map(|u| u.what).collect()
}

#[test]
fn a_construct_without_a_rule_is_named() {
    let cases = [
        ("a: number[]", "a;", "a value of type `number[]`"),
        ("", "for (const x of \"ab\") { x; }", "this kind of statement"),
        ("", "enum E { A }", "this kind of declaration"),
        ("s: string", "s.length;", "this kind of expression"),
        ("s: string", "s.trim();", "a call of a method"),
        ("", "/a/;", "this kind of literal"),
        ("", "String(1);", "the global `String`"),
        ("{ a }: { a: number }", "a;", "a value of type `{ a: number; }`"),
        ("a: bigint", "a + a;", "`+` on these values"),
        ("a: bigint", "-a;", "`-` on this value"),
        ("a: bigint", "a < a;", "`<` on these values"),
        ("a: bigint", "a === a;", "the equality of values of type bigint"),
        ("a: bigint", "a ? 1 : 2;", "the truth of a value of type bigint"),
        ("a: bigint", "`${a}`;", "the text of a value of type bigint"),
        ("a: string", "a & a;", "`&` on these values"),
        ("g: <T>(t: T) => T", "g;", "a generic function"),
        ("g: (...a: number[]) => void", "g;", "a rest parameter"),
        ("", "async function g() {}", "a value of type `Promise<void>`"),
        ("", "(async () => 1);", "an `async` function or a generator"),
    ];
    for (params, body, expected) in cases {
        assert_eq!(reasons(params, body), [expected], "{params} | {body}");
    }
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
