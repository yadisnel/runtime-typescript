//! A bad escape in a string ended the string token there, so the closing quote opened a second string that never
//! closed, and `"\u12"` gave two errors. The escape is now an error of its own and the string goes on to its quote.

use rtc_swc::ast::{EsVersion, Expr, Lit, ModuleItem, Stmt};
use rtc_swc::common::BytePos;
use rtc_swc::parser::error::SyntaxError;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// The errors of a module and whether its one statement is an expression statement holding a string.
fn parse(src: &str) -> (Vec<SyntaxError>, bool) {
    let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
    let input = StringInput::new(src, BytePos(1), end);
    let mut parser = Parser::new_from(Lexer::new(
        Syntax::Typescript(TsSyntax::default()),
        EsVersion::latest(),
        input,
        None,
    ));
    let module = parser.parse_module().expect("a module");
    let errors = parser
        .take_errors()
        .into_iter()
        .map(rtc_swc::parser::error::Error::into_kind)
        .collect();
    let string = matches!(
        &module.body[..],
        [ModuleItem::Stmt(Stmt::Expr(stmt))] if matches!(&*stmt.expr, Expr::Lit(Lit::Str(_)))
    );
    (errors, string)
}

#[test]
fn a_bad_escape_is_one_error_and_the_string_closes() {
    for src in [
        "\"\\u12\";",
        "\"\\xZZ\";",
        "'\\u{FFFFFF}';",
        "\"a\\u{12\" ;",
    ] {
        let (errors, string) = parse(src);
        assert_eq!(errors.len(), 1, "{src}: {errors:?}");
        assert!(string, "{src}: one string statement");
    }
}
