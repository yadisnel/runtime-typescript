//! The functions that one scope declares with a body more than once: TS2393 at each declaration, and TS2323 too at those
//! with a body that the module exports.

use rtc_swc::ast::{Decl, FnDecl, Module, ModuleDecl, ModuleItem};

use crate::binder::Checker;

/// The functions of `all` that share their name with another of them, when more than one has a body.
fn repeated<'a>(all: &[&'a FnDecl]) -> Vec<&'a FnDecl> {
    let bodies = |name: &str| all.iter().filter(|f| *f.ident.sym == *name && f.function.body.is_some()).count();
    all.iter().copied().filter(|function| bodies(&function.ident.sym) > 1).collect()
}

impl Checker {
    /// TS2393 at each declaration of a function of the scope with the statements `decls` that has several bodies.
    pub(crate) fn check_repeated_functions(&mut self, decls: &[Option<&FnDecl>]) {
        let all: Vec<&FnDecl> = decls.iter().copied().flatten().collect();
        for function in repeated(&all) {
            self.report_official(2393, function.ident.span, "Duplicate function implementation.".to_owned());
        }
    }

    /// TS2323 at each body of a function that `module` exports with several.
    pub(crate) fn check_repeated_exports(&mut self, module: &Module) {
        let exported = module.body.iter().filter_map(|item| match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
                Decl::Fn(function) => Some(function),
                _ => None,
            },
            _ => None,
        });
        let exported: Vec<&FnDecl> = exported.collect();
        for function in repeated(&exported).into_iter().filter(|function| function.function.body.is_some()) {
            let message = format!("Cannot redeclare exported variable '{}'.", function.ident.sym);
            self.report_official(2323, function.ident.span, message);
        }
    }
}
