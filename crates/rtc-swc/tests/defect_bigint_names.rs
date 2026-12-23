//! A `bigint` literal as a name. SWC stopped at `interface I { 1n: string }` with a token it did not expect, where
//! TypeScript reads the name and its checker refuses it (TS1539), and at `enum E { 1n }`, which is TS2452 as `enum E { 1 }`
//! is.

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::parser::error::SyntaxError;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// Whether `text` gives a program, and its errors.
fn read(text: &str) -> (bool, Vec<SyntaxError>) {
    let end = BytePos(1 + u32::try_from(text.len()).expect("short"));
    let input = StringInput::new(text, BytePos(1), end);
    let lexer = Lexer::new(
        Syntax::Typescript(TsSyntax::default()),
        EsVersion::latest(),
        input,
        None,
    );
    let mut parser = Parser::new_from(lexer);
    let is_read = parser.parse_program().is_ok();
    let errors = parser.take_errors();
    (
        is_read,
        errors.into_iter().map(|error| error.into_kind()).collect(),
    )
}

#[test]
fn a_member_of_an_interface_may_be_named_by_a_bigint() {
    for text in [
        "interface I { 1n: string }",
        "interface I { readonly 2n?: string; 3n(): void }",
        "type T = { 0x10n: string };",
    ] {
        assert_eq!(read(text), (true, Vec::new()), "{text}");
    }
}

#[test]
fn a_member_of_an_enum_may_not() {
    for text in [
        "enum E { 1n }",
        "enum E { A, 0x10n = 2 }",
        "enum E { 1 }",
        "enum E { 1.5 = 3 }",
    ] {
        assert_eq!(read(text), (true, vec![SyntaxError::TS2452]), "{text}");
    }
}
