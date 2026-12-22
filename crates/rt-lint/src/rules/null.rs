//! `lint::eq-null`: `== null` on a value that can only be one of `null` and `undefined`.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{BinExpr, BinaryOp, Expr, Lit};
use rtc_types::intern::Type;

use crate::module::{Module, bare, bounds};

/// The comparisons that can say which of the two they want.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for expr in &module.nodes.exprs {
        if let Expr::Bin(binary) = expr {
            out.extend(comparison(module, binary));
        }
    }
}

fn comparison(module: &Module<'_>, binary: &BinExpr) -> Option<Diagnostic> {
    let exact = match binary.op {
        BinaryOp::EqEq => "===",
        BinaryOp::NotEq => "!==",
        _ => return None,
    };
    let is_null = |expr: &Expr| matches!(bare(expr), Expr::Lit(Lit::Null(_)));
    let (value, on_the_left) = match (is_null(&binary.left), is_null(&binary.right)) {
        (false, true) => (&binary.left, false),
        (true, false) => (&binary.right, true),
        _ => return None,
    };
    let word = only(module, value)?;
    let message = format!("the value may be `{word}` and never the other one");
    let found = module.finding(Code::LintEqNull, message, binary.span, &format!("write `{exact} {word}`"));
    let ((start, left), (right, end)) = (bounds(&binary.left), bounds(&binary.right));
    let (from, to, text) =
        if on_the_left { (start, right, format!("{word} {exact} ")) } else { (left, end, format!(" {exact} {word}")) };
    Some(if module.has_comment(from, to) { found } else { found.edit(module.span(from, to), text) })
}

/// The one of `null` and `undefined` that the value may be, when it may be only one.
fn only(module: &Module<'_>, value: &Expr) -> Option<&'static str> {
    let types = &module.program.types;
    let members = types.members(module.type_of(value)?);
    let has = |test: fn(&Type) -> bool| members.iter().any(|member| test(types.get(*member)));
    if has(|ty| matches!(ty, Type::Error | Type::Unknown | Type::Param(_) | Type::Instance { .. })) {
        return None;
    }
    match (has(|ty| matches!(ty, Type::Null)), has(|ty| matches!(ty, Type::Undefined | Type::Void))) {
        (true, false) => Some("null"),
        (false, true) => Some("undefined"),
        _ => None,
    }
}
