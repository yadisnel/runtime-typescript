//! `for (using name = value; …; …)` and its `await using` form, which TypeScript reads and SWC refused.

use rtc_swc::ast::{EsVersion, Module, ModuleItem, Stmt, VarDeclOrExpr};
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{BytePos, SourceMap, Spanned};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// The module of `src`, or how many errors it has.
fn parse(src: &str) -> Result<Module, usize> {
    let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
    let input = StringInput::new(src, BytePos(1), end);
    let syntax = Syntax::Typescript(TsSyntax::default());
    let lexer = Lexer::new(syntax, EsVersion::latest(), input, None);
    let mut parser = Parser::new_from(lexer);
    let module = parser.parse_module();
    match (module, parser.take_errors().len()) {
        (Ok(module), 0) => Ok(module),
        (Ok(_), errors) => Err(errors),
        (Err(_), errors) => Err(errors + 1),
    }
}

fn printed(module: &Module) -> String {
    let cm: Lrc<SourceMap> = Lrc::default();
    let mut out = Vec::new();
    let mut emitter = Emitter {
        cfg: Config::default(),
        cm: cm.clone(),
        comments: None,
        wr: JsWriter::new(cm, "\n", &mut out, None),
    };
    emitter.emit_module(module).expect("it prints");
    String::from_utf8(out).expect("text")
}

#[test]
fn a_using_declaration_heads_a_loop() {
    for (src, is_await, names) in [
        ("for(using a = f(); a.n; a.n--);", false, 1),
        ("for(await using a = f(), b = null;;);", true, 2),
        ("for(using using = f();;);", false, 1),
    ] {
        let module = parse(src).expect("it parses");
        let [ModuleItem::Stmt(Stmt::For(looping))] = module.body.as_slice() else {
            panic!("{src}")
        };
        let init = looping.init.as_ref().expect("a head");
        let VarDeclOrExpr::UsingDecl(using) = init else {
            panic!("{src}")
        };
        assert_eq!(
            (using.is_await, using.decls.len()),
            (is_await, names),
            "{src}"
        );
        assert_eq!(
            (init.span(), init.span().lo),
            (using.span, BytePos(5)),
            "{src}"
        );
        assert_eq!(printed(&module).trim_end(), src);
    }
}

#[test]
fn the_name_using_still_heads_a_loop() {
    for src in [
        "for (using;;);",
        "for (using = 1;;);",
        "for (using in []);",
        "for (using of of);",
        "for (using\n;;);",
    ] {
        let module = parse(src).expect("it parses");
        let is_declared = match &module.body[0] {
            ModuleItem::Stmt(Stmt::For(looping)) => {
                matches!(looping.init, Some(VarDeclOrExpr::UsingDecl(_)))
            }
            _ => false,
        };
        assert!(!is_declared, "{src}");
    }
}

#[test]
fn what_a_using_of_a_loop_cannot_be_is_an_error() {
    for src in [
        "for (using a;;);",
        "for (using a = 1, [b] = c;;);",
        "for (using a = 1);",
        "for (using a = 1,;;);",
        "for (using a = b of c);",
        "for (using\na = b;;);",
    ] {
        assert!(parse(src).is_err(), "{src}");
    }
}
