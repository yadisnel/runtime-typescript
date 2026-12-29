//! A comma after the last type argument, `A<string,>`. SWC took it, where TypeScript refuses it (TS1009). After the last
//! type parameter of a declaration there may be one.

use rtc_swc::ast::EsVersion;
use rtc_swc::common::{BytePos, Spanned};
use rtc_swc::parser::error::SyntaxError;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// The places, from 0, of the commas that are errors.
fn commas(text: &str) -> Vec<u32> {
    let end = BytePos(1 + u32::try_from(text.len()).expect("short"));
    let input = StringInput::new(text, BytePos(1), end);
    let mut parser = Parser::new_from(Lexer::new(
        Syntax::Typescript(TsSyntax::default()),
        EsVersion::latest(),
        input,
        None,
    ));
    assert!(parser.parse_program().is_ok(), "{text}");
    let errors = parser.take_errors();
    assert!(
        errors
            .iter()
            .all(|error| matches!(error.kind(), SyntaxError::TS1009)),
        "{text}: {errors:?}"
    );
    errors.iter().map(|error| error.span().lo.0 - 1).collect()
}

#[test]
fn a_comma_after_the_last_type_argument_is_an_error() {
    assert_eq!(commas("type T = A<string,>;"), [17]);
    assert_eq!(commas("type T = A<B<string , >>;"), [20]);
    assert_eq!(commas("f<string, (number),>(1);"), [18]);
    assert_eq!(commas("class C extends D<string,> {}"), [24]);
}

#[test]
fn a_comma_between_types_or_after_the_last_parameter_is_not() {
    for text in [
        "type T<A,> = A;",
        "function f<A,>(a: A) {}",
        "type T = A<string, number>;",
        "type T = A<(string)>;",
    ] {
        assert_eq!(commas(text), [], "{text}");
    }
}
