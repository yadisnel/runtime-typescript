//! The constants of the modules of `std/lang/`, such as `Math.PI`, which linking writes in the place of their names.

use rtc_swc::ast::{BinaryOp, Decl, Expr, Lit, Module, ModuleDecl, ModuleItem, Pat, UnaryOp};

/// The constants that `module` exports: each is a number, or an operation on numbers.
pub(crate) fn constants(module: &Module) -> Vec<(String, f64)> {
    let exports = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
            Decl::Var(var) => var.decls.first(),
            _ => None,
        },
        _ => None,
    });
    let values = exports.filter_map(|var| match &var.name {
        Pat::Ident(name) => Some((name.id.sym.to_string(), value_of(var.init.as_deref()?)?)),
        _ => None,
    });
    values.collect()
}

fn value_of(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Lit(Lit::Num(number)) => Some(number.value),
        Expr::Unary(unary) if unary.op == UnaryOp::Minus => value_of(&unary.arg).map(|value| -value),
        Expr::Bin(binary) if binary.op == BinaryOp::Div => Some(value_of(&binary.left)? / value_of(&binary.right)?),
        _ => None,
    }
}
