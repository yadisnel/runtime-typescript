//! What the parser says about a text that is not IR (009 T003, FR-002): the line and the reason.

use rtc_ir::parser::parse;

/// The error of `text`.
fn error(text: &str) -> String {
    parse(text).expect_err(text).to_string()
}

#[test]
fn a_module_names_what_is_wrong_in_its_declarations() {
    let cases = [
        ("", "line 1: expected `module`, found the end"),
        ("module ->", "line 1: expected a name, found `->`"),
        ("module \"a", "line 1: the quotes are not closed"),
        ("module \"a\\", "line 1: `\\` is not an escape"),
        ("module \"\\q\"", "line 1: `\\q` is not an escape"),
        ("module \"\\u{zz}\"", "line 1: `\\u{zz}` is not a code point"),
        ("module \"\\u{d800}\"", "line 1: a name cannot hold a lone surrogate"),
        ("module m\nshap 0", "line 2: `shap` does not start a declaration"),
        ("module m\n@", "line 2: expected a word, found `@`"),
        ("module m\nshape 1 P { }", "line 2: expected the index 0, found 1"),
        ("module m\nshape x P { }", "line 2: `x` is not a number in range"),
        ("module m\nshape 0 P { x f64 }", "line 2: expected `:`, found `f64`"),
        ("module m\nshape 0 P { x: f64 y: f64 }", "line 2: expected `,`, found `y`"),
        ("module m\nunion 0 = str | text", "line 2: `text` is not a type"),
        ("module m\nglobal 0 @x: struct<1", "line 2: expected `>`, found the end"),
        ("module m\nconstant 1 { }", "line 2: expected the index 0, found 1"),
        ("module m\nconstant 0 { array<decimal>(decimal x) }", "line 2: `x` is not the bits of a decimal"),
        ("module m\nconstant 0 { array<f64>(1.5) }", "line 2: `1.5` is not a part of a constant"),
        ("module m\ndeclare f() -> i1", "line 2: expected `@`, found `f`"),
        ("module m\ndeclare @f(rest str) -> i1", "line 2: the rest parameter is not an array"),
        ("module m\ndeclare @f(rest array<str>, str) -> i1", "line 2: the rest parameter is the last one"),
        ("module m\ndeclare @f(str, this ptr) -> i1", "line 2: the parameter `this` is the first one"),
        ("module m\ndeclare @f() i1", "line 2: expected `->`, found `i1`"),
        ("module m\nfn @f() -> void span(m.ts:1:1) { }", "line 2: the file `m.ts` is not declared"),
    ];
    for (text, expected) in cases {
        assert_eq!(error(text), expected, "{text}");
    }
}

#[test]
fn an_instruction_names_what_is_wrong_in_it() {
    let cases = [
        ("add v1, v2", "`add` is not an instruction"),
        ("safepoint.x", "`safepoint.x` is not an instruction"),
        ("iadd v1, v2", "`iadd` is not an instruction"),
        ("iadd.saturating v1, v2", "`iadd.saturating` is not an instruction"),
        ("icmp.lt v1, v2", "`icmp.lt` is not an instruction"),
        ("fcmp.slt v1, v2", "`fcmp.slt` is not an instruction"),
        ("store_field.fast v1, 0, v2", "`store_field.fast` is not an instruction"),
        ("load_bytes v1, v2", "`` is not a type"),
        ("load_bytes.i32.le v1, v2", "`i32.le` is not a type"),
        ("store_bytes.le v1, v2, v3", "`store_bytes.le` is not an instruction"),
        ("iconst.int 1", "`int` is not a type"),
        ("iconst.i64 9223372036854775808", "`9223372036854775808` is not a number in range"),
        ("fconst.f64 one", "`one` is not a float"),
        ("fconst.f32 nan_xyz", "`nan_xyz` is not a float"),
        ("bigconst 1.5", "`1.5` is not an integer"),
        ("bigconst -", "`-` is not an integer"),
        ("strconst a", "expected a string, found `a`"),
        ("bytesconst \"0\"", "the digits of the bytes are wrong"),
        ("bytesconst \"0g\"", "the digits of the bytes are wrong"),
        ("throw x1", "expected a value, found `x1`"),
        ("throw v+1", "expected a value, found `v+1`"),
        ("jump 1", "expected a block, found `1`"),
        ("instance_of v1, array<i1>", "`instance_of` takes a `struct` type"),
        ("checked_cast v1, ptr", "`checked_cast` takes a `struct` type"),
        ("iconst.i64 1 js(decimal)", "`decimal` is not a JavaScript type"),
        ("safepoint span(x:1)", "`x` is not a line"),
        ("safepoint span(o.ts:1:1)", "the file `o.ts` is not declared"),
    ];
    for (inst, expected) in cases {
        let text = format!("module m\nfile m.ts\nfn @f() -> void span(m.ts:1:1) {{\nblock0:\n{inst}\n}}");
        assert_eq!(error(&text), format!("line 5: {expected}"), "{inst}");
    }
}

#[test]
fn blocks_are_numbered_in_order() {
    let text = "module m\nfile m.ts\nfn @f() -> void span(m.ts:1:1) {\nblock1:\n    return\n}";
    assert_eq!(error(text), "line 4: expected block0, found block1");
    let text = "module m\nfile m.ts\nfn @f() -> void span(m.ts:1:1) {\nreturn\n}";
    assert_eq!(error(text), "line 4: expected a block, found `return`");
}
