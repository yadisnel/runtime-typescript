//! crates: rtc-swc
//! TypeScript, TSX and JavaScript parsing (006 FR-001, T017): any input, read as text, parses with each syntax without
//! a panic, and what parses prints back as code, plain and minified, without one either. Each parse runs on a thread
//! with the 256 MiB stack of 006 FR-003, as `rtc-syntax` runs it.

use rtc_swc::ast::EsVersion;
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::comments::SingleThreadedComments;
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::SourceMap;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{EsSyntax, Parser, StringInput, Syntax, TsSyntax};

const STACK: usize = 256 << 20;

fn parse(src: &str, syntax: Syntax) {
    let cm = Lrc::new(SourceMap::default());
    let fm = cm.new_source_file(src);
    let comments = SingleThreadedComments::default();
    let input = StringInput::new(&fm.src, fm.start_pos, fm.end_pos);
    let mut parser = Parser::new_from(Lexer::new(syntax, EsVersion::latest(), input, Some(&comments)));
    let program = parser.parse_program();
    let _ = parser.take_errors();
    drop(parser);
    if let Ok(program) = program {
        for minify in [false, true] {
            let mut buf = Vec::new();
            let mut emitter = Emitter {
                cfg: Config::default().with_minify(minify),
                cm: cm.clone(),
                comments: Some(&comments),
                wr: JsWriter::new(cm.clone(), "\n", &mut buf, None),
            };
            let _ = emitter.emit_program(&program);
        }
    }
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
