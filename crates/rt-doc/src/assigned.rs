//! What a module puts in a function after its declaration: `i32.parse = (text) => …`.

use rt_lsp::handlers::bytes_of;
use rt_lsp::names::Place;
use rt_lsp::outline::What;
use rtc_swc::ast::{
    AssignTarget, Decl, Expr, MemberProp, Module, ModuleDecl, ModuleItem, Pat, SimpleAssignTarget, Stmt, VarDeclarator,
};

use crate::declared::{Declared, line};
use crate::members::member;

/// What the statements of a module put in `owner`, in their order.
pub(crate) fn to(text: &str, module: &Module, owner: &str) -> Vec<Declared> {
    let one = |item: &ModuleItem| {
        let ModuleItem::Stmt(Stmt::Expr(statement)) = item else { return None };
        let Expr::Assign(assign) = &*statement.expr else { return None };
        let AssignTarget::Simple(SimpleAssignTarget::Member(target)) = &assign.left else { return None };
        let (Expr::Ident(object), MemberProp::Ident(name)) = (&*target.obj, &target.prop) else { return None };
        let (what, signature) = signature(text, module, &name.sym, &assign.right);
        (*object.sym == *owner).then(|| member(text, &name.sym, what, signature, Place::of(0, item).start))
    };
    module.body.iter().filter_map(one).collect()
}

/// How a member with a value is declared: with its parameters, or with the type that the module writes for the value.
fn signature(text: &str, module: &Module, name: &str, value: &Expr) -> (What, String) {
    match value {
        Expr::Arrow(arrow) => {
            let head = line(text, bytes_of(arrow).start..bytes_of(arrow.body.as_ref()).start);
            let head = head.trim_end_matches("=>").trim_end();
            let (word, head) = head.strip_prefix("async ").map_or(("", head), |head| ("async ", head));
            (What::Method, format!("{word}{name}{head}"))
        }
        Expr::Ident(value) => {
            let ty = type_of(text, module, &value.sym).unwrap_or_else(|| format!(": typeof {}", value.sym));
            (What::Property, format!("{name}{ty}"))
        }
        _ => (What::Property, format!("{name} = {}", line(text, bytes_of(value)))),
    }
}

/// The type that a module writes for one of its variables, with its colon.
fn type_of(text: &str, module: &Module, name: &str) -> Option<String> {
    let declares = |item| match item {
        &ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(ref export)) => Some(&export.decl),
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some(decl),
        _ => None,
    };
    let one = |declarator: &VarDeclarator| match &declarator.name {
        Pat::Ident(ident) if *ident.id.sym == *name => {
            ident.type_ann.as_ref().map(|ty| line(text, bytes_of(ty.as_ref())))
        }
        _ => None,
    };
    module.body.iter().filter_map(declares).find_map(|decl| match decl {
        Decl::Var(var) => var.decls.iter().find_map(one),
        _ => None,
    })
}
