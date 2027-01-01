//! Shorter statements for a release build: a block of one statement goes without its braces, and the declarations that
//! follow each other are one. `true`, `false` and `undefined` are operations on a number.

use rtc_swc::ast::{Bool, Decl, Expr, Lit, Module, ModuleItem, Number, Stmt, UnaryExpr, UnaryOp};
use rtc_swc::common::{DUMMY_SP, Spanned as _};
use rtc_syntax::walk_mut::{Change, change_module};

use crate::names::binding;

/// Takes out the braces that `module` does not need and joins its declarations. Those that tell which `if` has an `else` come back with the
/// parentheses.
pub(crate) fn shorten(module: &mut Module) {
    change_module(module, &mut Blocks);
    for item in &mut module.body {
        if let ModuleItem::Stmt(stmt) = item {
            statement(stmt);
        }
    }
    joined(&mut module.body, |item| match item {
        ModuleItem::Stmt(stmt) => Some(stmt),
        ModuleItem::ModuleDecl(_) => None,
    });
}

struct Blocks;

impl Change for Blocks {
    fn expr(&mut self, expr: &mut Expr) {
        let (op, number) = match &*expr {
            Expr::Lit(Lit::Bool(Bool { value, .. })) => (UnaryOp::Bang, u8::from(!value)),
            Expr::Ident(name) if &*name.sym == "undefined" && binding(name) == 0 => (UnaryOp::Void, 0),
            _ => return,
        };
        let arg = Expr::Lit(Lit::Num(Number { span: DUMMY_SP, value: f64::from(number), raw: None }));
        *expr = Expr::Unary(UnaryExpr { span: expr.span(), op, arg: Box::new(arg) });
    }

    fn statements(&mut self, stmts: &mut Vec<Stmt>) {
        stmts.iter_mut().for_each(statement);
        joined(stmts, |stmt| Some(stmt));
    }
}

/// Joins each declaration of variables to the one before it of the same kind. `stmt_of` gives the statement of an item.
fn joined<T>(items: &mut Vec<T>, stmt_of: fn(&mut T) -> Option<&mut Stmt>) {
    items.dedup_by(|next, last| {
        let (Some(Stmt::Decl(Decl::Var(next))), Some(Stmt::Decl(Decl::Var(last)))) = (stmt_of(next), stmt_of(last))
        else {
            return false;
        };
        let is_same = next.kind == last.kind;
        if is_same {
            last.decls.append(&mut next.decls);
        }
        is_same
    });
}

fn statement(stmt: &mut Stmt) {
    match stmt {
        Stmt::If(branch) => {
            body(&mut branch.cons);
            branch.alt.iter_mut().for_each(|alt| body(alt));
        }
        Stmt::While(looping) => body(&mut looping.body),
        Stmt::For(looping) => body(&mut looping.body),
        Stmt::ForOf(looping) => body(&mut looping.body),
        Stmt::ForIn(looping) => body(&mut looping.body),
        Stmt::Labeled(labeled) => statement(&mut labeled.body),
        _ => {}
    }
}

/// What an `if` or a loop runs. A declaration is only right in a block, also after a label.
fn body(stmt: &mut Stmt) {
    if let Stmt::Block(block) = stmt
        && let [only] = block.stmts.as_mut_slice()
        && !matches!(only, Stmt::Decl(_) | Stmt::Labeled(_))
    {
        *stmt = std::mem::take(only);
    }
    statement(stmt);
}
