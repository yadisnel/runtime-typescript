//! The rewrites of `specs/016-diagnostics/contracts/rewrites.md`: what each one leaves, and when there is none.

use rtc_diag::fix::apply;
use rtc_diag::{Code, Diagnostic, Edit, Origin, Source, Span};
use rtc_hints::rewrites::{complete, rewrites};
use rtc_syntax::parse::FileKind;

/// The text with every rewrite of a code made; nothing when it has none.
fn made(code: Code, text: &str) -> Option<String> {
    let edits: Vec<Edit> =
        rewrites(text, FileKind::Ts, 0).into_iter().filter(|r| r.code == code).flat_map(|r| r.edits).collect();
    if edits.is_empty() { None } else { Some(apply(text, &edits).expect("the edits do not overlap").text) }
}

fn becomes(code: Code, text: &str, expected: &str) {
    assert_eq!(made(code, text).as_deref(), Some(expected), "{text}");
}

fn stays(code: Code, text: &str) {
    assert_eq!(made(code, text), None, "{text}");
}

#[test]
fn any_becomes_unknown() {
    becomes(
        Code::StrictAny,
        "function f(a: any): any { return a as any; }",
        "function f(a: unknown): unknown { return a as unknown; }",
    );
    becomes(Code::StrictAny, "type T = { any: any[] };", "type T = { any: unknown[] };");
    stays(Code::StrictAny, "const any = 1;");
}

#[test]
fn a_loose_comparison_becomes_strict() {
    becomes(Code::StrictLooseEquality, "a == b;", "a === b;");
    becomes(Code::StrictLooseEquality, "a == b != (c == d);", "a === b !== (c === d);");
    becomes(Code::StrictLooseEquality, "a /* == */ != /* != */ b;", "a /* == */ !== /* != */ b;");
    stays(Code::StrictLooseEquality, "a === b;");
}

#[test]
fn a_loop_over_keys_becomes_one_over_a_list_of_them() {
    let code = Code::StrictForIn;
    becomes(code, "for (const key in totals) {}", "for (const key of Object.keys(totals)) {}");
    becomes(code, "for (key /* in */ in a.b()) {}", "for (key /* in */ of Object.keys(a.b())) {}");
    becomes(
        code,
        "for (const k in (a)) for (const j in b) ;",
        "for (const k of Object.keys((a))) for (const j of Object.keys(b)) ;",
    );
    stays(code, "for (const key in a, b) {}");
    stays(code, "for (const key of a) {}");
}

#[test]
fn a_thrown_text_becomes_an_error() {
    let code = Code::StrictThrowNonError;
    becomes(code, "throw \"failed\";", "throw new Error(\"failed\");");
    becomes(code, "throw `no ${name}`", "throw new Error(`no ${name}`)");
    becomes(code, "throw (\"failed\");", "throw new Error((\"failed\"));");
    stays(code, "throw 1;");
    stays(code, "throw failed;");
}

#[test]
fn the_imports_and_exports_of_commonjs_become_those_of_modules() {
    let code = Code::StrictRequire;
    becomes(code, "export = config;", "export default config;");
    becomes(code, "export /* = */ = { a: 1 };", "export /* = */ default { a: 1 };");
    becomes(code, "import fs = require(\"fs\");", "import fs from \"fs\";");
    becomes(code, "import fs = require( 'fs' )", "import fs from 'fs'");
    stays(code, "export import fs = require(\"fs\");");
    stays(code, "import type fs = require(\"fs\");");
    stays(code, "import a = B.c;");
}

#[test]
fn a_var_that_a_block_could_hold_becomes_let() {
    let code = Code::StrictVar;
    becomes(code, "var count = 0;\ncount += 1;", "let count = 0;\ncount += 1;");
    becomes(code, "export var a = 1, b;", "export let a = 1, b;");
    becomes(code, "// count\na.count;\nvar count = 0;", "// count\na.count;\nlet count = 0;");
    becomes(
        code,
        "function f() { var a = 1; return a; }\nfunction g(a: number) {}",
        "function f() { let a = 1; return a; }\nfunction g(a: number) {}",
    );
    becomes(code, "var { a, b: [c, ...d], e = 1, ...f } = g;", "let { a, b: [c, ...d], e = 1, ...f } = g;");
    becomes(code, "if (x) { var a = 1; a; }", "if (x) { let a = 1; a; }");
    becomes(
        code,
        "try { var a = 1; } catch { var b = 1; } finally { var c = 1; }",
        "try { let a = 1; } catch { let b = 1; } finally { let c = 1; }",
    );
    becomes(
        code,
        "class A { static { var a = 1; } constructor() { var b = 1; } m() { var c = 1; } }",
        "class A { static { let a = 1; } constructor() { let b = 1; } m() { let c = 1; } }",
    );
    becomes(code, "const f = () => { var a = 1; };", "const f = () => { let a = 1; };");
    becomes(code, "switch (x) { case 1: var a = 1; a; }", "switch (x) { case 1: let a = 1; a; }");
    becomes(code, "const $b = 1; var b = 1;", "const $b = 1; let b = 1;");
}

#[test]
fn a_var_of_a_loop_becomes_let_when_its_turns_do_not_share_it() {
    let code = Code::StrictVar;
    becomes(code, "for (var i = 0; i < 3; i += 1) { a(i); }", "for (let i = 0; i < 3; i += 1) { a(i); }");
    becomes(code, "for (var a of b) { a; }", "for (let a of b) { a; }");
    becomes(code, "while (x) { var a = 1; a; }", "while (x) { let a = 1; a; }");
    becomes(
        code,
        "do { const f = () => { var a: number; a = 1; }; } while (x);",
        "do { const f = () => { let a: number; a = 1; }; } while (x);",
    );
    stays(code, "while (x) { var a; a = 1; }");
    stays(code, "for (var i = 0; i < 3; i += 1) { list.push(() => i); }");
}

#[test]
fn the_vars_of_blocks_apart_become_let_each() {
    let code = Code::StrictVar;
    becomes(
        code,
        "for (var i = 0; i < 3; ) {}\nfor (var i = 0; i < 3; ) {}",
        "for (let i = 0; i < 3; ) {}\nfor (let i = 0; i < 3; ) {}",
    );
    stays(code, "if (x) { var a = 1; }\nif (y) { var a: number; }");
    stays(code, "var a = 1;\nvar a = 2;");
    stays(code, "var a = 1;\nfor (var a of b) {}");
    stays(code, "for (var a of b) {}\nfor (var a of b) {}\na;");
}

#[test]
fn a_var_seen_outside_its_block_stays() {
    let code = Code::StrictVar;
    stays(code, "count = 1;\nvar count = 0;");
    stays(code, "function f(a: number) { var a = 1; }");
    stays(code, "if (x) { var a = 1; }\na;");
    stays(code, "for (var i = 0; i < 3; i += 1) {}\ni;");
    stays(code, "switch (x) { case 1: var a = 1; case 2: a; }");
    for bare in [
        "if (x) var a = 1;",
        "if (x) {} else var a = 1;",
        "while (x) var a = 1;",
        "do var a = 1; while (x)",
        "for (;;) var a = 1;",
        "for (const b of c) var a = 1;",
        "for (const b in c) var a = 1;",
        "a: var b = 1;",
    ] {
        stays(code, bare);
    }
}

#[test]
fn a_text_that_does_not_parse_has_no_rewrites() {
    assert!(rewrites("var a = ;", FileKind::Ts, 0).is_empty());
}

#[test]
fn the_diagnostics_of_the_project_get_their_rewrites() {
    let text = "var a = 1;\nif (a == 1) var b = 2;\n";
    let source = |path: &str, origin| Source { path: path.to_owned(), text: text.to_owned(), origin };
    let sources = [
        source("tsconfig.json", Origin::Project),
        source("src/a.ts", Origin::Project),
        source("src/a.ts", Origin::Dependency("a".to_owned())),
    ];
    let at = |code: Code, file, start| code.diagnostic("m").at(Span { file, start, end: start + 3 }, "");
    let own = at(Code::StrictVar, 1, 0).edit(Span { file: 1, start: 0, end: 0 }, "own");
    let found = vec![
        at(Code::StrictVar, 0, 0),
        at(Code::StrictVar, 1, 0),
        own.clone(),
        at(Code::StrictLooseEquality, 1, 15),
        at(Code::StrictVar, 1, 23),
        at(Code::StrictVar, 2, 0),
        Diagnostic::error("project::manifest", "m"),
    ];
    let edits: Vec<Vec<Edit>> = complete(found, &sources).into_iter().map(|d| d.edits).collect();
    let edit = |start, end, text: &str| vec![Edit { span: Span { file: 1, start, end }, text: text.to_owned() }];
    assert_eq!(edits, [vec![], edit(0, 3, "let"), own.edits, edit(17, 19, "==="), vec![], vec![], vec![]]);
}

#[test]
fn a_member_with_an_old_name_takes_the_new_one() {
    let edits = |text: &str| -> Vec<(u32, String)> {
        let found = rewrites(text, FileKind::Ts, 0);
        assert!(found.iter().all(|rewrite| rewrite.code == Code::StrictAnnexB), "{found:?}");
        found.into_iter().flat_map(|rewrite| rewrite.edits).map(|edit| (edit.span.start, edit.text)).collect()
    };
    assert_eq!(edits("a.trimLeft();"), [(2, "trimStart".to_owned())]);
    assert_eq!(edits("a.trimRight().b; d.toGMTString();"), [(2, "trimEnd".to_owned()), (19, "toUTCString".to_owned())]);
    assert_eq!(edits("a.substr(1); a.trim(); a[trimLeft]; trimLeft();"), []);
}
