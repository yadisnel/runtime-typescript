//! Trees the parser never makes, which rt's own passes build: non-finite numbers, printed as `2e308` or a
//! division, and negative literals next to a minus. Each prints as code with the same meaning, and the printed code
//! parses again with no error.

use rtc_swc::ast::{
    BigInt, BigIntValue, BinExpr, BinaryOp, CallExpr, Callee, Class, ClassDecl, Decl, EsVersion,
    Expr, ExprStmt, Ident, KeyValueProp, Lit, Module, ModuleItem, Number, ObjectLit, ParenExpr,
    Prop, PropName, PropOrSpread, Stmt, UnaryExpr, UnaryOp,
};
use rtc_swc::codegen::text_writer::{JsWriter, WriteJs as _};
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{BytePos, DUMMY_SP, SourceMap};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax};

fn num(value: f64) -> Box<Expr> {
    Box::new(Expr::Lit(Lit::Num(Number {
        span: DUMMY_SP,
        value,
        raw: None,
    })))
}

fn ident(sym: &str) -> Ident {
    Ident {
        span: DUMMY_SP,
        ctxt: Default::default(),
        sym: sym.into(),
        optional: false,
    }
}

fn name(sym: &str) -> Box<Expr> {
    Box::new(Expr::Ident(ident(sym)))
}

fn unary(op: UnaryOp, arg: Box<Expr>) -> Box<Expr> {
    Box::new(Expr::Unary(UnaryExpr {
        span: DUMMY_SP,
        op,
        arg,
    }))
}

fn bin(op: BinaryOp, left: Box<Expr>, right: Box<Expr>) -> Box<Expr> {
    Box::new(Expr::Bin(BinExpr {
        span: DUMMY_SP,
        op,
        left,
        right,
    }))
}

fn call(callee: Box<Expr>) -> Box<Expr> {
    Box::new(Expr::Call(CallExpr {
        callee: Callee::Expr(callee),
        ..CallExpr::default()
    }))
}

fn expr(expr: Box<Expr>) -> Stmt {
    Stmt::Expr(ExprStmt {
        span: DUMMY_SP,
        expr,
    })
}

fn class_extending(super_class: Box<Expr>) -> Stmt {
    let class = Class {
        super_class: Some(super_class),
        ..Class::default()
    };
    Stmt::Decl(Decl::Class(ClassDecl {
        ident: ident("A"),
        declare: false,
        class: Box::new(class),
    }))
}

fn print(stmt: Stmt, minify: bool) -> String {
    let module = Module {
        span: DUMMY_SP,
        body: vec![ModuleItem::Stmt(stmt)],
        shebang: None,
    };
    let cm = Lrc::new(SourceMap::default());
    let mut out = Vec::new();
    let mut emitter = Emitter {
        cfg: Config::default().with_minify(minify),
        cm: cm.clone(),
        comments: None,
        wr: JsWriter::new(cm, "\n", &mut out, None),
    };
    emitter.emit_module(&module).expect("printed");
    String::from_utf8(out).expect("UTF-8")
}

fn parse_errors(src: &str) -> usize {
    let end = BytePos(1 + u32::try_from(src.len()).expect("a short text"));
    let input = StringInput::new(src, BytePos(1), end);
    let mut parser = Parser::new_from(Lexer::new(
        Syntax::Es(Default::default()),
        EsVersion::latest(),
        input,
        None,
    ));
    let parsed = parser.parse_module();
    parser.take_errors().len() + usize::from(parsed.is_err())
}

#[test]
fn built_trees_print_as_code_of_the_same_meaning() {
    let (inf, nan, neg_inf) = (f64::INFINITY, f64::NAN, f64::NEG_INFINITY);
    let cases: Vec<(Stmt, &str, &str)> = vec![
        (expr(unary(UnaryOp::Minus, num(-1.0))), "- -1;\n", "- -1;"),
        (
            expr(bin(BinaryOp::Sub, name("a"), num(-1.0))),
            "a - -1;\n",
            "a- -1;",
        ),
        (expr(call(num(inf))), "2e308();\n", "2e308();"),
        (expr(call(num(nan))), "(0 / 0)();\n", "(0/0)();"),
        (expr(call(num(neg_inf))), "(-1 / 0)();\n", "(-1/0)();"),
        (
            class_extending(num(inf)),
            "class A extends 2e308 {\n}\n",
            "class A extends 2e308{}",
        ),
        (
            class_extending(num(nan)),
            "class A extends (0 / 0) {\n}\n",
            "class A extends(0/0){}",
        ),
        (
            class_extending(num(neg_inf)),
            "class A extends (-1 / 0) {\n}\n",
            "class A extends(-1/0){}",
        ),
        (
            expr(bin(BinaryOp::Exp, num(neg_inf), num(2.0))),
            "(-1 / 0) ** 2;\n",
            "(-1/0)**2;",
        ),
        (
            expr(bin(BinaryOp::Exp, num(2.0), num(inf))),
            "2 ** 2e308;\n",
            "2**2e308;",
        ),
        (
            expr(bin(BinaryOp::Mul, name("a"), num(nan))),
            "a * (0 / 0);\n",
            "a*(0/0);",
        ),
        (
            expr(unary(UnaryOp::Minus, num(neg_inf))),
            "- (-1 / 0);\n",
            "- (-1/0);",
        ),
        (
            expr(unary(UnaryOp::Void, num(inf))),
            "void 2e308;\n",
            "void 2e308;",
        ),
    ];
    for (stmt, plain, minified) in cases {
        for (minify, expected) in [(false, plain), (true, minified)] {
            let printed = print(stmt.clone(), minify);
            assert_eq!(printed, expected);
            assert_eq!(parse_errors(&printed), 0, "{printed}");
        }
    }
}

#[test]
fn a_non_finite_key_and_a_large_negative_bigint_print_as_code_of_the_same_meaning() {
    let key = PropName::Num(Number {
        span: DUMMY_SP,
        value: f64::INFINITY,
        raw: None,
    });
    let prop = PropOrSpread::Prop(Box::new(Prop::KeyValue(KeyValueProp {
        key,
        value: num(1.0),
    })));
    let object = Box::new(Expr::Object(ObjectLit {
        span: DUMMY_SP,
        props: vec![prop],
    }));
    let paren = Box::new(Expr::Paren(ParenExpr {
        span: DUMMY_SP,
        expr: object,
    }));
    let value = BigIntValue::parse_bytes(b"-12345678901234567890", 10).expect("digits");
    let big = Box::new(Expr::Lit(Lit::BigInt(BigInt {
        span: DUMMY_SP,
        value: Box::new(value),
        raw: None,
    })));
    let cases: Vec<(Stmt, &str, &str)> = vec![
        (expr(paren), "({\n    Infinity: 1\n});\n", "({Infinity:1});"),
        (
            expr(big),
            "-12345678901234567890n;\n",
            "-0xab54a98ceb1f0ad2n;",
        ),
    ];
    for (stmt, plain, minified) in cases {
        for (minify, expected) in [(false, plain), (true, minified)] {
            let printed = print(stmt.clone(), minify);
            assert_eq!(printed, expected);
            assert_eq!(parse_errors(&printed), 0, "{printed}");
        }
    }
}

#[test]
fn negative_numbers_minify_to_their_shortest_form() {
    let cases = [
        (-12_345_678.0, "-12345678;\n", "-0xbc614e;"),
        (-0.000_123, "-0.000123;\n", "-123e-6;"),
        (-0.5, "-0.5;\n", "-.5;"),
    ];
    for (value, plain, minified) in cases {
        for (minify, expected) in [(false, plain), (true, minified)] {
            let printed = print(expr(num(value)), minify);
            assert_eq!(printed, expected);
            assert_eq!(parse_errors(&printed), 0, "{printed}");
        }
    }
}

#[test]
fn a_writer_may_leave_out_the_semicolon_before_a_brace() {
    let source = "class A{a=1;#b;static{f0();}}while(x0);if(y0){g0();}for(;;){break;}switch(z0){case 1:h0();}let s=`};${k0}`;";
    let end = BytePos(1 + u32::try_from(source.len()).expect("a short text"));
    let input = StringInput::new(source, BytePos(1), end);
    let syntax = Syntax::Es(Default::default());
    let mut parser = Parser::new_from(Lexer::new(syntax, EsVersion::latest(), input, None));
    let module = parser.parse_module().expect("a module");
    let cm = Lrc::new(SourceMap::default());
    let (mut out, mut places) = (Vec::new(), Vec::new());
    let mut emitter = Emitter {
        cfg: Config::default().with_minify(true),
        cm: cm.clone(),
        comments: None,
        wr: JsWriter::new(cm, "\n", &mut out, Some(&mut places)).omitting_last_semi(true),
    };
    emitter.emit_module(&module).expect("printed");
    emitter.wr.commit_pending_semi().expect("printed");
    let printed = String::from_utf8(out).expect("UTF-8");
    assert_eq!(
        printed,
        "class A{a=1;#b;static{f0()}}while(x0);if(y0){g0()}for(;;){break}switch(z0){case 1:h0()}let s=`};${k0}`;"
    );
    assert_eq!(parse_errors(&printed), 0);
    // Each name is at the place of the map.
    for name in ["f0", "x0", "y0", "g0", "z0", "h0", "k0"] {
        let written = source.find(name).expect("the name");
        let lo = BytePos(1 + u32::try_from(written).expect("a short text"));
        let (_, at) = places
            .iter()
            .find(|(place, _)| *place == lo)
            .expect("its place");
        assert!(
            printed[at.col as usize..].starts_with(name),
            "{name}: {at:?}"
        );
    }
}
