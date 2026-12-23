//! How island code computes 64-bit integers (009 T022, FR-017): each program of `crates/rtc-tests/lower/js` gives the
//! marks of its `.ir` file and the text of its `.out` file, and the interpreter checks that a `number` has every value
//! marked so. `RT_LOWER_BLESS=1` rewrites the `.ir` files. The other tests have a function per rule.

#[path = "support/native.rs"]
mod native;
mod support;

use std::path::{Path, PathBuf};

use native::lowered;
use rtc_ir::inst::JsNumber;
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;
use rtc_ir::{Initializers, Program};
use rtc_lower::{Options, js_lowering};
use support::Machine;

/// The largest whole number with every smaller one.
const MAX_EXACT: i64 = (1 << 53) - 1;

#[test]
fn programs_have_their_marks_and_run() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/lower/js");
    let entries = std::fs::read_dir(folder).expect("the programs").map(|e| e.expect("an entry").path());
    let mut programs: Vec<PathBuf> = entries.filter(|p| p.extension().is_some_and(|e| e == "ts")).collect();
    programs.sort();
    assert_eq!(programs.len(), 4);
    let mut wrong = Vec::new();
    for path in programs {
        let text = std::fs::read_to_string(&path).expect("a program");
        let mut lowered = lowered(&text, Options::default());
        assert_eq!(lowered.unsupported, [], "{}", path.display());
        js_lowering::mark(&mut lowered.program);
        let ir: String = lowered.program.modules.iter().map(print).collect();
        let file = path.with_extension("ir");
        if std::env::var_os("RT_LOWER_BLESS").is_some() {
            std::fs::write(&file, &ir).expect("the IR is written");
        }
        if std::fs::read_to_string(&file).unwrap_or_default() != ir {
            wrong.push(format!("{}: another IR\n{ir}", path.display()));
        }
        let expected = std::fs::read_to_string(path.with_extension("out")).expect("an .out file");
        let ran = Machine::new(&lowered.program).run("main.ts#run");
        if ran != Ok(expected) {
            wrong.push(format!("{}: gives {ran:?}", path.display()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The marks of the functions of a module, given without its header, in order.
fn marks(text: &str) -> Vec<Option<JsNumber>> {
    let module = parse(&format!("module m\nfile m.ts\n{text}")).expect("a module");
    assert_eq!(verify(&module), Ok(()), "{text}");
    let mut program = Program { modules: vec![module], initializers: Initializers::default() };
    js_lowering::mark(&mut program);
    let functions = program.modules.iter().flat_map(|module| &module.functions);
    functions.flat_map(|f| &f.blocks).flat_map(|block| &block.insts).map(|inst| inst.js).collect()
}

/// The one mark of the instructions of a function that have 64-bit integers.
fn mark(text: &str) -> JsNumber {
    let found: Vec<JsNumber> = marks(text).into_iter().flatten().collect();
    assert!(!found.is_empty() && found.iter().all(|mark| *mark == found[0]), "{found:?}\n{text}");
    found[0]
}

const fn number_if(is_number: bool) -> JsNumber {
    if is_number { JsNumber::Number } else { JsNumber::BigInt }
}

#[test]
fn a_function_without_64_bit_integers_has_no_marks() {
    let marks = marks(
        "fn @f(v0: i32) -> i32 span(m.ts:1:1) {
block0:
    v1 = iadd.checked v0, v0
    return v1
}",
    );
    assert_eq!(marks, [None, None]);
}

#[test]
fn an_operation_is_a_number_up_to_the_last_exact_one() {
    // The operand is an `i32`: from -2^31 to 2^31 - 1.
    for (op, last) in [
        ("iadd", MAX_EXACT - i64::from(i32::MAX)),
        ("isub", MAX_EXACT + i64::from(i32::MIN)),
        ("imul", (1 << 22) - 1),
        ("idiv", MAX_EXACT),
        ("irem", MAX_EXACT),
    ] {
        for (constant, is_number) in [(last, true), (last + 1, false)] {
            let text = format!(
                "fn @f(v0: i32) -> i1 span(m.ts:1:1) {{
block0:
    v1 = sext.i64 v0
    v2 = iconst.i64 {constant}
    v3 = {op}.checked v1, v2
    v4 = icmp.eq v3, v2
    return v4
}}"
            );
            assert_eq!(mark(&text), number_if(is_number), "{op} {constant}");
        }
    }
}

#[test]
fn an_unsigned_operation_is_a_number_in_its_range() {
    // The operand is a `u32`: up to 2^32 - 1.
    for (op, constant, is_number) in [
        ("iadd", 1, true),
        // It can go under 0, where the low bits are a large number.
        ("isub", 1, false),
        ("imul", (1 << 21) - 1, true),
        ("imul", (1 << 21) + 1, false),
        ("idiv", 3, true),
        ("irem", 3, true),
        ("iadd", -1, false),
    ] {
        let text = format!(
            "fn @f(v0: u32) -> i1 span(m.ts:1:1) {{
block0:
    v1 = uext.u64 v0
    v2 = iconst.u64 {constant}
    v3 = {op}.wrapping.unsigned v1, v2
    v4 = icmp.eq v3, v2
    return v4
}}"
        );
        assert_eq!(mark(&text), number_if(is_number), "{op} {constant}");
    }
}

/// A loop whose variable goes from `start` in steps of 1 while `test`, a comparison of `v3` and `v1`, holds, or while it
/// does not.
fn looping(ty: &str, step: &str, [start, limit]: [i64; 2], test: &str, while_it_holds: bool) -> String {
    let edges = if while_it_holds { "block2, block3" } else { "block3, block2" };
    let sign = if ty == "u64" { ".unsigned" } else { "" };
    format!(
        "fn @f() -> void span(m.ts:1:1) {{
block0:
    v0 = iconst.{ty} {start}
    v1 = iconst.{ty} {limit}
    v2 = iconst.{ty} 1
    jump block1(v0)
block1(v3: {ty}):
    v4 = icmp.{test}
    branch v4, {edges}
block2:
    v5 = {step}.wrapping{sign} v3, v2
    jump block1(v5)
block3:
    return
}}"
    )
}

#[test]
fn the_condition_of_a_loop_bounds_its_variable() {
    let (up, down) = (("iadd", [0, 100]), ("isub", [100, 10]));
    // A condition, the same with its operands exchanged, the opposite one, and whether it bounds the variable.
    for (ty, (step, bounds), cond, turned, opposite, is_number) in [
        ("i64", up, "slt", "sgt", "sge", true),
        ("i64", up, "sle", "sge", "sgt", true),
        ("i64", down, "sgt", "slt", "sle", true),
        ("i64", down, "sge", "sle", "slt", true),
        ("i64", ("isub", [5, 10]), "slt", "sgt", "sge", false),
        ("i64", up, "ne", "ne", "eq", false),
        ("i64", ("iadd", [5, 5]), "eq", "eq", "ne", true),
        ("u64", up, "ult", "ugt", "uge", true),
        ("u64", up, "ule", "uge", "ugt", true),
        ("u64", down, "ugt", "ult", "ule", true),
        ("u64", down, "uge", "ule", "ult", true),
        // Without a sign, a comparison says nothing of a variable that may be negative.
        ("i64", ("iadd", [-5, 100]), "ult", "ugt", "uge", false),
    ] {
        let expected = number_if(is_number);
        for (test, while_it_holds) in [
            (format!("{cond} v3, v1"), true),
            (format!("{turned} v1, v3"), true),
            (format!("{opposite} v3, v1"), false),
        ] {
            let text = looping(ty, step, bounds, &test, while_it_holds);
            assert_eq!(mark(&text), expected, "{text}");
        }
    }
}

#[test]
fn a_value_that_other_code_sees_is_a_bigint() {
    let returned = "fn @f() -> i64 span(m.ts:1:1) {
block0:
    v0 = iconst.i64 1
    return v0
}";
    let taken = "fn @f(v0: i64) -> i1 span(m.ts:1:1) {
block0:
    v1 = icmp.eq v0, v0
    return v1
}";
    let bits = "fn @f() -> i1 span(m.ts:1:1) {
block0:
    v0 = iconst.i64 6
    v1 = band v0, v0
    v2 = icmp.eq v1, v0
    return v2
}";
    for text in [returned, taken, bits] {
        assert_eq!(mark(text), JsNumber::BigInt, "{text}");
    }
}

#[test]
fn an_index_has_the_mark_of_a_wide_element() {
    for (element, expected) in [("i64", JsNumber::BigInt), ("f64", JsNumber::Number)] {
        let text = format!(
            "fn @f(v0: array<{element}>) -> void span(m.ts:1:1) {{
block0:
    v1 = iconst.i64 0
    v2 = load_elem v0, v1
    store_elem v0, v1, v2
    return
}}"
        );
        assert_eq!(mark(&text), expected, "{element}");
    }
}

#[test]
fn a_function_has_both_when_they_do_not_meet() {
    let marks = marks(
        "fn @f(v0: i32, v1: i64) -> i1 span(m.ts:1:1) {
block0:
    v2 = sext.i64 v0
    v3 = icmp.sgt v2, v2
    v4 = iadd.checked v1, v1
    v5 = icmp.sgt v4, v1
    return v5
}",
    );
    let (number, big) = (Some(JsNumber::Number), Some(JsNumber::BigInt));
    assert_eq!(marks, [number, number, big, big, None]);
}

#[test]
fn a_negative_integer_without_its_sign_is_another() {
    let extended = ("uext.i64 v0", "imul.checked v1, v2");
    let divided = ("sext.i64 v0", "idiv.wrapping.unsigned v1, v2");
    let signed = ("sext.i64 v0", "idiv.wrapping v1, v2");
    for ((from, op), is_number) in [(extended, false), (divided, false), (signed, true)] {
        let text = format!(
            "fn @f(v0: i32) -> i1 span(m.ts:1:1) {{
block0:
    v1 = {from}
    v2 = iconst.i64 3
    v3 = {op}
    v4 = icmp.eq v3, v2
    return v4
}}"
        );
        assert_eq!(mark(&text), number_if(is_number), "{op}");
    }
}
