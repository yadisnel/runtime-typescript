//! With `export_default_from`, `export v from "m"` gives an export specifier the original generator stopped on
//! (`unimplemented!`). rt prints it first, without braces, and the printed code parses to the same tree.

use rtc_swc::ast::{EsVersion, Module};
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{BytePos, SourceMap};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{EsSyntax, Parser, StringInput, Syntax};

fn parse(src: &str) -> Module {
    let syntax = Syntax::Es(EsSyntax {
        export_default_from: true,
        ..EsSyntax::default()
    });
    let end = BytePos(1 + u32::try_from(src.len()).expect("a short text"));
    let input = StringInput::new(src, BytePos(1), end);
    let mut parser = Parser::new_from(Lexer::new(syntax, EsVersion::latest(), input, None));
    let module = parser.parse_module().expect("a module");
    assert!(parser.take_errors().is_empty(), "{src}");
    module
}

fn print(module: &Module, minify: bool) -> String {
    let cm = Lrc::new(SourceMap::default());
    let mut out = Vec::new();
    let mut emitter = Emitter {
        cfg: Config::default().with_minify(minify),
        cm: cm.clone(),
        comments: None,
        wr: JsWriter::new(cm, "\n", &mut out, None),
    };
    emitter.emit_module(module).expect("printed");
    String::from_utf8(out).expect("UTF-8")
}

/// The tree without its positions, which differ between the source and the printed code.
fn shape(module: &Module) -> String {
    let text = format!("{module:?}");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("span: ") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find([',', '}']).unwrap_or(rest.len());
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[test]
fn export_default_from_prints_its_default_first() {
    let cases = [
        (
            "export v from \"m\";",
            "export v from \"m\";\n",
            "export v from\"m\";",
        ),
        (
            "export default from \"m\";",
            "export default from \"m\";\n",
            "export default from\"m\";",
        ),
        (
            "export w, * as ns from \"m\";",
            "export w, * as ns from \"m\";\n",
            "export w,*as ns from\"m\";",
        ),
        (
            "export x, { a, b as c } from \"m\";",
            "export x, { a, b as c } from \"m\";\n",
            "export x,{a,b as c}from\"m\";",
        ),
    ];
    for (src, plain, minified) in cases {
        let module = parse(src);
        for (minify, expected) in [(false, plain), (true, minified)] {
            let printed = print(&module, minify);
            assert_eq!(printed, expected);
            assert_eq!(shape(&parse(&printed)), shape(&module), "{printed}");
        }
    }
}
