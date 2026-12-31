//! The addresses of the runtime that a project turns on with a file of its own: that file has only the handler that the
//! library makes for the address (`contracts/reserved-paths.md`).

use rtc_swc::ast::{
    Callee, Decl, Expr, ImportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem, Pat, Stmt, VarDecl,
};
use rtc_syntax::parse::{FileKind, parse_file};

use crate::router::METHODS;

/// The module of the library with the functions that make the handlers.
const STORAGE: &str = "rt:storage";
/// The start of the pattern of each address, whether more segments follow it, and the function that makes its handler.
const GIVEN: [(&str, bool, &str); 2] = [("/_rt/img", false, "imageRoute"), ("/_rt/storage/*", true, "localRoute")];

/// The function of [`STORAGE`] that makes the handler of the address `pattern`, if a project may have it.
pub(crate) fn maker(pattern: &str) -> Option<&'static str> {
    let is_it = |(address, goes_on, _): &(&str, bool, &str)| {
        if *goes_on { pattern.starts_with(address) } else { pattern == *address }
    };
    GIVEN.into_iter().find(is_it).map(|(_, _, maker)| maker)
}

/// Whether each method that the module `source` answers has a handler that `maker` makes.
pub(crate) fn is_given(source: &[u8], maker: &str) -> bool {
    let Some(module) = parse_file(source, FileKind::Ts).program else { return false };
    let Some(maker) = imported(&module, maker) else { return false };
    let handlers = declared(&module).filter(|(_, value)| makes(value, &maker)).map(|(name, _)| name);
    let handlers: Vec<&str> = handlers.collect();
    let mut answers = 0;
    for item in &module.body {
        let ModuleItem::ModuleDecl(decl) = item else { continue };
        let is_right = match decl {
            ModuleDecl::Import(_) => true,
            ModuleDecl::ExportDecl(export) => match &export.decl {
                Decl::Var(var) => {
                    let methods = named(var).filter(|(name, _)| METHODS.contains(name));
                    methods.fold(true, |is_right, (name, value)| {
                        answers += 1;
                        let is_known = matches!(value, Expr::Ident(value) if handlers.contains(&&*value.sym));
                        is_right && (handlers.contains(&name) || is_known)
                    })
                }
                Decl::Fn(function) => !METHODS.contains(&&*function.ident.sym),
                _ => true,
            },
            // What another module gives, or another name of something here, is not seen.
            _ => false,
        };
        if !is_right {
            return false;
        }
    }
    answers > 0
}

/// The name that `module` gives to the export `wanted` of [`STORAGE`].
fn imported(module: &Module, wanted: &str) -> Option<String> {
    let imports = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) if import.src.value == *STORAGE => Some(import),
        _ => None,
    });
    imports.flat_map(|import| &import.specifiers).find_map(|specifier| {
        let ImportSpecifier::Named(named) = specifier else { return None };
        let is_it = match &named.imported {
            None => &*named.local.sym == wanted,
            Some(ModuleExportName::Ident(name)) => &*name.sym == wanted,
            Some(ModuleExportName::Str(_)) => false,
        };
        is_it.then(|| named.local.sym.to_string())
    })
}

/// The constants of the top level of `module` with their values.
fn declared(module: &Module) -> impl Iterator<Item = (&str, &Expr)> {
    let variables = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => variable(&export.decl),
        ModuleItem::Stmt(Stmt::Decl(decl)) => variable(decl),
        ModuleItem::ModuleDecl(_) | ModuleItem::Stmt(_) => None,
    });
    variables.flat_map(named)
}

fn variable(decl: &Decl) -> Option<&VarDecl> {
    if let Decl::Var(var) = decl { Some(var) } else { None }
}

/// The variables of `var` that have a name and a value.
fn named(var: &VarDecl) -> impl Iterator<Item = (&str, &Expr)> {
    var.decls.iter().filter_map(|one| match (&one.name, one.init.as_deref()) {
        (Pat::Ident(name), Some(value)) => Some((&*name.id.sym, value)),
        _ => None,
    })
}

/// Whether `value` is a call of `maker`.
fn makes(value: &Expr, maker: &str) -> bool {
    let Expr::Call(call) = value else { return false };
    matches!(&call.callee, Callee::Expr(callee) if matches!(callee.as_ref(), Expr::Ident(name) if &*name.sym == maker))
}
