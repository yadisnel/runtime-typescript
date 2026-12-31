//! The native numeric types in the checker: the literals each takes, the conversions rt
//! makes on its own and what the operators give, with the declarations of the environment every project has.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rtc_swc::ast::BinaryOp;
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_syntax::source_map::LineIndex;
use rtc_types::numeric::{Literal, Misfit, Native, Outcome, operate};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");

/// The diagnostics of a program, each with its code, line and column.
fn found(text: &str) -> Vec<(String, u32, u32, String)> {
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let program = Linked { file: File { name: "main.ts", text }, module, imports: HashMap::new() };
    let checked = check_linked(vec![program], ENVIRONMENT);
    let place = |start: u32| LineIndex::new(text).position(start);
    let told = |d: rtc_types::Diagnostic| {
        let at = place(d.start);
        (d.code.to_owned(), at.line, at.column, d.message)
    };
    checked.diagnostics.into_iter().map(told).collect()
}

/// The programs of a folder of the strict suite whose name starts with `prefix`.
fn suite(folder: &str, prefix: &str) -> Vec<(PathBuf, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/strict").join(folder);
    let mut programs: Vec<(PathBuf, String)> = std::fs::read_dir(folder)
        .expect("the folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "ts"))
        .filter(|path| path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix)))
        .map(|path| (path.clone(), std::fs::read_to_string(path).expect("a program")))
        .collect();
    programs.sort();
    programs
}

#[test]
fn the_accepted_programs_have_no_error() {
    let programs = suite("accepted", "numbers-");
    assert!(programs.len() >= 4, "{}", programs.len());
    for (path, text) in programs {
        assert_eq!(found(&text), [], "{}", path.display());
    }
}

#[test]
fn each_rejected_program_has_its_code_and_its_rewrite_none() {
    let programs = suite("rejected", "num-");
    assert_eq!(programs.len(), 10);
    for (path, text) in programs {
        let found = found(&text);
        if path.to_string_lossy().ends_with(".fixed.ts") {
            assert_eq!(found, [], "{}", path.display());
            continue;
        }
        let expected = std::fs::read_to_string(path.with_extension("expected")).expect("the expected file");
        let [(code, line, column, message)] = found.as_slice() else { panic!("{}: {found:?}", path.display()) };
        let head = format!("error[{code}]: {message}\n --> src/main.ts:{line}:{column}\n");
        assert!(expected.starts_with(&head), "{}: {head}", path.display());
    }
}

/// Programs over `a: A` and `b: B`, and the code each gives; an empty one asks for none.
const FORMS: &[(&str, &str)] = &[
    // The widening matrix, cell by cell where it says no.
    ("export function f(a: i32): u32 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: i32): u64 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: i32): f32 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: u32): i32 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: u32): f32 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: i64): i32 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: i64): u64 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: i64): number { return a; }", "num::implicit-narrowing"),
    ("export function f(a: u64): i64 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: u64): f64 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: f32): i32 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: f32): u8 { return a; }", "num::implicit-narrowing"),
    ("export function f(a: number): f32 { return a; }", "num::implicit-narrowing"),
    // The places a conversion is made in.
    ("declare function take(a: u8): void; export function f(a: i32): void { take(a); }", "num::implicit-narrowing"),
    ("export function f(a: number): void { let b: i32 = 0; b = a; console.log(b); }", "num::implicit-narrowing"),
    ("export function f(a: u8 | undefined): i32 | undefined { return a; }", ""),
    ("export function f(a: i32): string | number { return a; }", ""),
    ("export function f(a: i32): string { return a; }", "type::not-assignable"),
    ("export function f(a: string): i32 { return a; }", "type::not-assignable"),
    // Inside another type the values are stored as they are: there is no conversion.
    ("export function f(a: i32[]): number[] { return a; }", "type::not-assignable"),
    ("export function f(a: { n: u8 }): { n: i32 } { return a; }", "type::not-assignable"),
    ("export function f(a: i32[]): readonly i32[] { return a; }", ""),
    // Literals.
    ("export const a: u8 = -1;", "num::literal-range"),
    ("export const a: i32 = 2147483648;", "num::literal-range"),
    ("export const a: i32 = 1e10;", "num::literal-range"),
    ("export const a: u64 = 18446744073709551616;", "num::literal-range"),
    ("export const a: i64 = 1e40;", "num::literal-range"),
    ("export const a: i64 = 0.1;", "num::literal-fraction"),
    ("export const a: u8[] = [1, 256];", "num::literal-range"),
    ("export const a: { n: u8 } = { n: 1.5 };", "num::literal-fraction"),
    ("export const a: i32 = (+5); export const b: i32 = 1e3; export const c: i32 = 0b11 + 0o7;", ""),
    ("export const a: u8 | i32 = 300; export const b: i32 | string = \"a\"; export const c: number | i32 = 1.5;", ""),
    ("enum Size { Small = 1, Large = 1000 } export const a: i32 = Size.Large;", ""),
    ("enum Size { Small = 1, Large = 1000 } export const a: u8 = Size.Large;", "num::literal-range"),
    // A literal beside a native type in what a union of functions takes.
    (
        "class Held { or(other: i32): i32 { return other; } } class Gone { or<T>(other: T): T { return other; } } export function f(a: Held | Gone): i32 { return a.or(0); }",
        "",
    ),
    (
        "class Held { or(other: i32): i32 { return other; } } class Gone { or<T>(other: T): T { return other; } } export function f(a: Held | Gone): i32 { return a.or(0.5); }",
        "num::literal-fraction",
    ),
    (
        "class Held { or(other: i32): i32 { return other; } } class Gone { or<T>(other: T): T { return other; } } export function f(a: Held | Gone, b: i32): i32 { return a.or(b); }",
        "",
    ),
    (
        "class Held { or(other: i32): i32 { return other; } } class Gone { or<T>(other: T): T { return other; } } export function f(a: Held | Gone, b: i64): void { a.or(b); }",
        "type::not-assignable",
    ),
    // Operators.
    ("export function f(a: i32, b: i32): i32 { return a / b; }", "num::implicit-narrowing"),
    ("export function f(a: i32, b: i32): i32 { return a ** b; }", "num::implicit-narrowing"),
    ("export function f(a: f32, b: f32): f32 { return a / b; }", ""),
    ("export function f(a: i32, b: u32): i64 { return a + b; }", ""),
    ("export function f(a: i32, b: u32): i32 { return a + b; }", "num::implicit-narrowing"),
    ("export function f(a: i32, b: f32): number { return a * b; }", ""),
    ("export function f(a: i64, b: number): number { return a + b; }", "num::mixed-operands"),
    ("export function f(a: u64, b: i64): number { return a % b; }", "num::mixed-operands"),
    ("export function f(a: i64): i64 { return (a & 1) << 2; }", ""),
    ("export function f(a: i64, b: number): i64 { return a & b; }", "num::mixed-operands"),
    // A `bigint` beside a number of any type; an operator that takes neither is no mix.
    ("export function f(a: bigint, b: number) { return a + b; }", "num::bigint-mix"),
    ("export function f(a: 2, b: bigint | string) { return a - (b as bigint); }", "num::bigint-mix"),
    ("export function f(a: i64, b: bigint) { return a * b; }", "num::bigint-mix"),
    ("export function f(a: number, b: bigint) { return a ** b; }", "num::bigint-mix"),
    ("export function f(a: bigint, b: bigint) { return a >>> b; }", "type::other"),
    ("export function f(a: u8, b: u32): u32 { return a | b; }", ""),
    ("export function f(a: i32, b: number): number { return (a ^ b) + (b >>> 0) + (b >> a); }", ""),
    ("export function f(a: i32): i32 { a += 1; a -= a; a++; --a; return -a + +a + ~a; }", ""),
    ("export function f(a: u8, b: i32): u8 { a += b; return a; }", "num::implicit-narrowing"),
    ("export function f(a: f32): number { return ~a; }", ""),
    ("export function f(a: i64, b: number): boolean { return a < b || a === b || b >= a; }", ""),
    ("export function f(a: i32, b: string): boolean { return a === b; }", "type::comparison"),
    ("export function f(a: i32, b: string): string { return a + b; }", ""),
    // The literals of a branch beside a native one.
    ("export function f(a: i64, b: i64): i64 { const from = a < 0 ? 0 : a; return b - from; }", ""),
    ("export function f(a: i64, b: boolean): i64 { return (b ? a : (1)) * (b ? (a > 1 ? 2 : -3) : a); }", ""),
    ("export function f(a: i64, b: boolean): i64 { const c = b ? a : 1.5; return c; }", "num::literal-fraction"),
    ("export function f(a: u8, b: boolean): u8 { const c = b ? a : 256; return c; }", "num::literal-range"),
    ("export function f(a: i64, b: boolean): string { const c = b ? a : \"n\"; return `${c}`; }", ""),
    // The other uses of a number.
    ("export const a: i32 = 60 * 60 + 1.5;", "num::literal-fraction"),
    ("export const a: i32 = 7 / 2;", "num::implicit-narrowing"),
    ("export function f(a: u8, b: i32): i32 { return a * 1000 + b % 7; }", ""),
    ("export function f(a: i32, b: string[]): string | undefined { return b[a]; }", ""),
    ("export function f(a: i64): string { return `${a}` + a.toString(); }", ""),
    ("export function f(a: i32): number { return Math.max(a, 1.5); }", ""),
    ("export function f(a: i32 | string): string { return typeof a === \"number\" ? \"n\" : a; }", ""),
    ("export function f(a: i32): i32 | string { return a || \"none\"; }", ""),
    ("export function f<T extends i32>(a: T): i32 { return a + 1; }", ""),
    // A refinement leaves the native type as it is.
    ("export const n: i32 & { readonly __min?: 1 } = 10;", ""),
    ("export const n: { a?: i32 & { readonly __min?: 1 } } = { a: 10 };", ""),
    ("export function f(a: i32): i32 & { readonly __min?: 1 } { return a; }", ""),
    ("export const n: u8 & { readonly __min?: 1 } = 256;", "num::literal-range"),
    ("export const n: i32 & { readonly __min?: 1 } = 1.5;", "num::literal-fraction"),
];

#[test]
fn each_form_gives_its_code() {
    let mut wrong = Vec::new();
    for (text, code) in FORMS {
        let found = found(text);
        let fits = match found.as_slice() {
            [] => code.is_empty(),
            [(one, ..)] => one == code,
            _ => false,
        };
        if !fits {
            wrong.push(format!("{text}\n  wants {code:?}, has {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_literal_is_read_exactly() {
    let read = |raw: &str, negative| Literal::read(raw, raw.replace('_', "").parse().unwrap_or(0.0), negative);
    assert_eq!(read("9223372036854775807", false), Literal::Integer(i128::from(i64::MAX)));
    assert_eq!(read("9223372036854775808", true), Literal::Integer(i128::from(i64::MIN)));
    assert_eq!(read("1_000", false), Literal::Integer(1000));
    assert_eq!(read("0xFF", false), Literal::Integer(255));
    assert_eq!(read("0", true), Literal::Integer(0));
    assert_eq!(read("1.50", true), Literal::Fraction);
    assert_eq!(read("1e60", false), Literal::Huge);
    assert_eq!(Literal::of_number(-3.0), Literal::Integer(-3));
}

#[test]
fn a_type_takes_the_literals_of_its_range() {
    assert_eq!(Native::U8.takes_literal(Literal::Integer(256)), Err(Misfit::Range));
    assert_eq!(Native::U8.takes_literal(Literal::Fraction), Err(Misfit::Fraction));
    assert_eq!(Native::F32.takes_literal(Literal::Fraction), Ok(()));
    assert_eq!(Native::named("u64"), Some(Native::U64));
    assert_eq!(Native::named("f64"), None);
}

#[test]
fn an_operator_gives_the_smallest_type_that_holds_both() {
    let add = |left, right| operate(BinaryOp::Add, Some(left), Some(right));
    assert_eq!(add(Native::U8, Native::I32), Outcome::Native(Native::I32));
    assert_eq!(add(Native::U32, Native::I32), Outcome::Native(Native::I64));
    assert_eq!(add(Native::U8, Native::F32), Outcome::Native(Native::F32));
    assert_eq!(add(Native::I32, Native::F32), Outcome::Number);
    assert_eq!(add(Native::I64, Native::F32), Outcome::Mixed);
    assert_eq!(operate(BinaryOp::LShift, Some(Native::U8), Some(Native::I64)), Outcome::Native(Native::U8));
    assert_eq!(operate(BinaryOp::BitOr, Some(Native::U64), Some(Native::I64)), Outcome::Mixed);
}
