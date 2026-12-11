//! A JSX element or fragment whose children reach the end of the file was reported as an unexpected end of file, at
//! the end, without naming the element. The error is now `UnterminatedJSXContents` at the opening tag.

use rtc_swc::ast::EsVersion;
use rtc_swc::common::{BytePos, Spanned};
use rtc_swc::parser::error::SyntaxError;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// The error that stops the parse of a TSX module, with its span as byte offsets.
fn fatal(src: &str) -> (SyntaxError, u32, u32) {
    let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
    let input = StringInput::new(src, BytePos(1), end);
    let syntax = Syntax::Typescript(TsSyntax {
        tsx: true,
        ..Default::default()
    });
    let mut parser = Parser::new_from(Lexer::new(syntax, EsVersion::latest(), input, None));
    let error = parser.parse_module().expect_err("an unclosed element");
    let span = error.span();
    (error.into_kind(), span.lo.0 - 1, span.hi.0 - 1)
}

#[test]
fn an_unclosed_element_is_reported_at_its_opening_tag() {
    assert_eq!(
        fatal("const v = <div>open"),
        (SyntaxError::UnterminatedJSXContents, 10, 15)
    );
    assert_eq!(
        fatal("const v = <a><b>x</b>"),
        (SyntaxError::UnterminatedJSXContents, 10, 13)
    );
    assert_eq!(
        fatal("const v = <>{1}"),
        (SyntaxError::UnterminatedJSXContents, 10, 12)
    );
}

#[test]
fn a_closed_element_still_parses() {
    let src = "const v = <div><>{1}</></div>;";
    let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
    let input = StringInput::new(src, BytePos(1), end);
    let syntax = Syntax::Typescript(TsSyntax {
        tsx: true,
        ..Default::default()
    });
    let mut parser = Parser::new_from(Lexer::new(syntax, EsVersion::latest(), input, None));
    assert!(parser.parse_module().is_ok());
    assert!(parser.take_errors().is_empty());
}
