//! With `ascii_only` and a target below ES2015, the original wrote an identifier with a character outside the Basic
//! Multilingual Plane as a quoted pair of surrogate escapes, `let "𝑎" = 1`, which does not parse. Those
//! targets have no escape for such a character in a name: rt keeps the character in a name and quotes the escapes in
//! a property key, where a string is allowed.

use rtc_swc::ast::{EsVersion, Program};
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{BytePos, SourceMap};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax};

fn parse(src: &str) -> Program {
    let end = BytePos(1 + u32::try_from(src.len()).expect("a short text"));
    let input = StringInput::new(src, BytePos(1), end);
    let mut parser = Parser::new_from(Lexer::new(
        Syntax::Es(Default::default()),
        EsVersion::latest(),
        input,
        None,
    ));
    let program = parser.parse_program().expect("a program");
    assert!(parser.take_errors().is_empty(), "{src}");
    program
}

fn print(program: &Program, target: EsVersion, minify: bool) -> String {
    let cm = Lrc::new(SourceMap::default());
    let mut out = Vec::new();
    let mut cfg = Config::default().with_minify(minify).with_target(target);
    cfg.ascii_only = true;
    let mut emitter = Emitter {
        cfg,
        cm: cm.clone(),
        comments: None,
        wr: JsWriter::new(cm, "\n", &mut out, None),
    };
    emitter.emit_program(program).expect("printed");
    String::from_utf8(out).expect("UTF-8")
}

#[test]
fn an_astral_name_prints_as_code_that_parses() {
    let program = parse("let \u{1D44E} = 1; a.\u{1D44E}; ({ \u{1D44E}: 2 });");
    for (target, plain) in [
        (
            EsVersion::Es5,
            "let \u{1D44E} = 1;\na.\u{1D44E};\n({\n    \"\\uD835\\uDC4E\": 2\n});\n",
        ),
        (
            EsVersion::Es2015,
            "let \\u{1D44E} = 1;\na.\\u{1D44E};\n({\n    \\u{1D44E}: 2\n});\n",
        ),
    ] {
        let printed = print(&program, target, false);
        assert_eq!(printed, plain);
        parse(&printed);
        parse(&print(&program, target, true));
    }
}

#[test]
fn an_astral_string_prints_as_a_code_point_escape_from_es2015() {
    let program = parse("x = \"\u{1F600}\u{7F}\";");
    assert_eq!(
        print(&program, EsVersion::Es2015, false),
        "x = \"\\u{1F600}\\x7f\";\n"
    );
    assert_eq!(
        print(&program, EsVersion::Es5, false),
        "x = \"\\uD83D\\uDE00\\x7f\";\n"
    );
}
