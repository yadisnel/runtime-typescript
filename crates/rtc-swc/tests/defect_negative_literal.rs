//! A built tree can hold a negative number or `bigint` literal, which the parser never makes. Printed where a unary
//! expression needs parentheses (the object of a member, a callee, the base of `**`), the original wrote `-1.5.x`,
//! which reads as `-(1.5.x)`; rt wraps the literal.

use rtc_swc::ast::{
    BigInt, BigIntValue, BinExpr, BinaryOp, CallExpr, Callee, Expr, ExprStmt, IdentName, Lit,
    MemberExpr, MemberProp, Module, ModuleItem, Number, Stmt,
};
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{DUMMY_SP, SourceMap};

fn num(value: f64) -> Box<Expr> {
    Box::new(Expr::Lit(Lit::Num(Number {
        span: DUMMY_SP,
        value,
        raw: None,
    })))
}

fn big(text: &str) -> Box<Expr> {
    let value = BigIntValue::parse_bytes(text.as_bytes(), 10).expect("digits");
    Box::new(Expr::Lit(Lit::BigInt(BigInt {
        span: DUMMY_SP,
        value: Box::new(value),
        raw: None,
    })))
}

fn member(obj: Box<Expr>) -> Box<Expr> {
    let prop = MemberProp::Ident(IdentName {
        span: DUMMY_SP,
        sym: "x".into(),
    });
    Box::new(Expr::Member(MemberExpr {
        span: DUMMY_SP,
        obj,
        prop,
    }))
}

fn call(callee: Box<Expr>) -> Box<Expr> {
    Box::new(Expr::Call(CallExpr {
        callee: Callee::Expr(callee),
        ..CallExpr::default()
    }))
}

fn power(left: Box<Expr>) -> Box<Expr> {
    Box::new(Expr::Bin(BinExpr {
        span: DUMMY_SP,
        op: BinaryOp::Exp,
        left,
        right: num(2.0),
    }))
}

fn print(expr: Box<Expr>, minify: bool) -> String {
    let stmt = Stmt::Expr(ExprStmt {
        span: DUMMY_SP,
        expr,
    });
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

#[test]
fn a_negative_literal_is_wrapped_where_a_unary_expression_would_be() {
    let cases: [(Box<Expr>, &str, &str); 7] = [
        (member(num(-1.5)), "(-1.5).x;\n", "(-1.5).x;"),
        (member(num(-0.0)), "(-0).x;\n", "(-0).x;"),
        (call(num(-2.0)), "(-2)();\n", "(-2)();"),
        (power(num(-3.0)), "(-3) ** 2;\n", "(-3)**2;"),
        (member(big("-12")), "(-12n).x;\n", "(-12n).x;"),
        (power(big("-12")), "(-12n) ** 2;\n", "(-12n)**2;"),
        (num(-1.5), "-1.5;\n", "-1.5;"),
    ];
    for (expr, plain, minified) in cases {
        assert_eq!(print(expr.clone(), false), plain);
        assert_eq!(print(expr, true), minified);
    }
}

#[test]
fn a_positive_literal_keeps_its_printing() {
    assert_eq!(print(member(num(42.0)), false), "42..x;\n");
    assert_eq!(print(member(num(1.5)), true), "1.5.x;");
    assert_eq!(print(member(big("12")), false), "12n.x;\n");
    assert_eq!(print(power(num(3.0)), false), "3 ** 2;\n");
}
