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

#[test]
fn a_high_surrogate_before_a_braced_escape_is_two_escapes() {
    // `\uD83D` then `\u{1F438}`: valid JavaScript (test262), which read the braced escape as the low half of a pair.
    for src in [
        "\"\\uD83D\\u{1F438}\";",
        "\"\\uDC18\\uD83D\\u{1F438}\";",
        "'\\uD83D\\u{41}';",
    ] {
        let (errors, string) = parse(src);
        assert!(errors.is_empty(), "{src}: {errors:?}");
        assert!(string, "{src}");
    }
    let (errors, _) = parse("\"\\uD83D\\u12\";");
    assert_eq!(
        errors.len(),
        1,
        "a short escape after a high surrogate is still an error"
    );
}

#[test]
fn the_repeated_regexp_flag_is_the_first_in_the_source() {
    use rtc_swc::ast::{Expr, Lit, ModuleItem, Stmt};
    for (src, flag) in [
        ("/a/visualstudiocode;", 's'),
        ("/a/gimsuyg;", 'g'),
        ("/a/ii;", 'i'),
        ("/a/dvd;", 'd'),
    ] {
        let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
        let input = StringInput::new(src, BytePos(1), end);
        let mut parser = Parser::new_from(Lexer::new(
            Syntax::Typescript(TsSyntax::default()),
            EsVersion::latest(),
            input,
            None,
        ));
        let module = parser.parse_module().expect("a module");
        assert!(
            matches!(&module.body[..], [ModuleItem::Stmt(Stmt::Expr(e))] if matches!(&*e.expr, Expr::Lit(Lit::Regex(_))))
        );
        let repeated: Vec<char> = parser
            .take_errors()
            .into_iter()
            .filter_map(|e| match e.into_kind() {
                SyntaxError::DuplicatedRegExpFlags(c) => Some(c),
                _ => None,
            })
            .collect();
        assert_eq!(repeated, [flag], "{src}");
    }
}
