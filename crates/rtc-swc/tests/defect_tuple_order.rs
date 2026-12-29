//! A tuple type with a required element after one that may be left out, `[1?, 2]`. SWC stopped reading the program there,
//! where TypeScript reads it whole and its checker refuses the element (TS1257).

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

#[test]
fn a_required_element_after_an_optional_one_is_read() {
    for text in [
        "type T = [1?, 2];",
        "type T = [first?: 1, second: 2];",
        "type T = [1?, ...string[], 2];",
    ] {
        let end = BytePos(1 + u32::try_from(text.len()).expect("short"));
        let input = StringInput::new(text, BytePos(1), end);
        let syntax = Syntax::Typescript(TsSyntax::default());
        let mut parser = Parser::new_from(Lexer::new(syntax, EsVersion::latest(), input, None));
        assert!(parser.parse_program().is_ok(), "{text}");
        assert!(parser.take_errors().is_empty(), "{text}");
    }
}
