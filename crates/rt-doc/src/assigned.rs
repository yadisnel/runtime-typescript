//! What a module puts in a value: in a function after its declaration, `i32.parse = (text) => …`, or in an object where
//! it is written, `const metrics = { counter }`.

use rt_lsp::handlers::bytes_of;
use rt_lsp::names::Place;
use rt_lsp::outline::What;
use rtc_swc::ast::{
    AssignTarget, Decl, Expr, MemberProp, Module, ModuleDecl, ModuleItem, ObjectLit, Pat, Prop, PropOrSpread,
    SimpleAssignTarget, Stmt, VarDeclarator,
};

use crate::declared::{Declared, head_end, line, of_function};
use crate::members::{member, name_of};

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

/// What an object has where `decl` writes it, when it has no type of its own.
pub(crate) fn inside(text: &str, module: &Module, decl: &Decl) -> Vec<Declared> {
    let Decl::Var(var) = decl else { return Vec::new() };
    let [VarDeclarator { name: Pat::Ident(ident), init: Some(value), .. }] = &*var.decls else { return Vec::new() };
    match &**value {
        Expr::Object(object) if ident.type_ann.is_none() => of_object(text, module, object),
        _ => Vec::new(),
    }
}

fn of_object(text: &str, module: &Module, object: &ObjectLit) -> Vec<Declared> {
    let one = |prop: &PropOrSpread| {
        let PropOrSpread::Prop(prop) = prop else { return None };
        let start = Place::of(0, prop.as_ref()).start;
        match &**prop {
            Prop::Shorthand(name) => {
                let value = Expr::Ident(name.clone());
                Some(function(text, module, &name.sym).unwrap_or_else(|| {
                    let (what, signature) = signature(text, module, &name.sym, &value);
                    member(text, &name.sym, what, signature, start)
                }))
            }
            Prop::KeyValue(pair) => {
                let name = name_of(&pair.key)?;
                let (what, signature) = signature(text, module, &name, &pair.value);
                Some(member(text, &name, what, signature, start))
            }
            Prop::Method(method) => {
                let bytes = bytes_of(prop.as_ref());
                let head = line(text, bytes.start..head_end(&method.function, bytes.end));
                Some(member(text, &name_of(&method.key)?, What::Method, head, start))
            }
            _ => None,
        }
    };
    object.props.iter().filter_map(one).collect()
}

/// The function `name` of a module as a member, with its own documentation.
fn function(text: &str, module: &Module, name: &str) -> Option<Declared> {
    module.body.iter().find_map(|item| {
        let Decl::Fn(function) = declares(item)? else { return None };
        let head = of_function(text, function);
        let head = head.replacen("function ", "", 1);
        (*function.ident.sym == *name).then(|| member(text, name, What::Method, head, Place::of(0, item).start))
    })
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

/// What a statement declares.
fn declares(item: &ModuleItem) -> Option<&Decl> {
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => Some(&export.decl),
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some(decl),
        _ => None,
    }
}

/// The type that a module writes for one of its variables, with its colon.
fn type_of(text: &str, module: &Module, name: &str) -> Option<String> {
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
