//! crates: rtc-swc
//! TypeScript, TSX and JavaScript parsing (006 FR-001, T017): any input, read as text, parses with each syntax without
//! a panic. Each parse runs on a thread with the 256 MiB stack of 006 FR-003, as `rtc-syntax` runs it.

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::common::comments::SingleThreadedComments;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{EsSyntax, Parser, StringInput, Syntax, TsSyntax};

const STACK: usize = 256 << 20;

fn parse(src: &str, syntax: Syntax) {
    let comments = SingleThreadedComments::default();
    let end = BytePos(1 + u32::try_from(src.len()).unwrap_or(u32::MAX - 1));
    let lexer = Lexer::new(syntax, EsVersion::latest(), StringInput::new(src, BytePos(1), end), Some(&comments));
    let mut parser = Parser::new_from(lexer);
    let _ = parser.parse_program();
    let _ = parser.take_errors();
}

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let src = String::from_utf8_lossy(data).into_owned();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            parse(&src, Syntax::Typescript(TsSyntax { decorators: true, ..Default::default() }));
            parse(&src, Syntax::Typescript(TsSyntax { tsx: true, decorators: true, ..Default::default() }));
            parse(&src, Syntax::Es(EsSyntax { jsx: true, decorators: true, ..Default::default() }));
        })
        .expect("a parser thread")
        .join()
        .expect("no panic while parsing");
}
