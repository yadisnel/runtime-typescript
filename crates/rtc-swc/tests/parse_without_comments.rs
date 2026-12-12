//! A parser made without a comment store skips the comments it reads: the tree and the errors are those of a parser
//! that keeps them.

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::common::comments::{Comments, SingleThreadedComments};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{EsSyntax, Parser, StringInput, Syntax, TsSyntax};

/// The tree and the errors of `src`, as text, parsed with a comment store or without one.
fn parse(src: &str, syntax: Syntax, keep_comments: bool) -> String {
    let comments = SingleThreadedComments::default();
    let end = BytePos(1 + u32::try_from(src.len()).expect("a short text"));
    let input = StringInput::new(src, BytePos(1), end);
    let store: Option<&dyn Comments> = if keep_comments { Some(&comments) } else { None };
    let mut parser = Parser::new_from(Lexer::new(syntax, EsVersion::latest(), input, store));
    let result = parser.parse_program();
    format!("{result:?}\n{:?}", parser.take_errors())
}

const SOURCES: [&str; 8] = [
    "let a = 1; // a line comment at the end",
    "/* a block */ let b = 2; /* another\n on two lines */\nb;",
    "let c = 3 /* inside \u{2028} a separator */ + 4;\n// one\n// two\n",
    "#!/usr/bin/env node\nlet d = 4; /** doc */ function f() {}",
    "x = 1 <!-- an HTML-like comment\n--> another\n",
    "const e = <div>{/* in JSX */}</div>; // after",
    "type T = /* in a type */ string; // line \u{2029} paragraph",
    "/* never closed",
];

#[test]
fn a_parser_without_a_comment_store_gives_the_same_tree() {
    let syntaxes = [
        Syntax::Typescript(TsSyntax {
            tsx: true,
            ..TsSyntax::default()
        }),
        Syntax::Es(EsSyntax {
            jsx: true,
            ..EsSyntax::default()
        }),
    ];
    for src in SOURCES {
        for syntax in syntaxes {
            assert_eq!(parse(src, syntax, false), parse(src, syntax, true), "{src}");
        }
    }
}
