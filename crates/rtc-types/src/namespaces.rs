//! Namespaces of declarations (007 T018, FR-001): a `namespace` block of a declaration file, such as the `JSX`
//! namespace of `rt:ui/jsx-runtime`, holds types that qualified names reach (`JSX.Element`). A program's own
//! namespaces are `strict::namespace`; their values are not modelled.

use std::collections::HashMap;

use rtc_swc::ast::{Decl, Ident, ModuleDecl, ModuleItem, Stmt, TsModuleDecl, TsModuleName, TsNamespaceBody};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{TypeId, well_known};

impl Checker {
    /// The namespace a declaration opens: its block's types hoisted in a scope of their own, which the namespace
    /// keeps; its index in the table of namespaces.
    pub(crate) fn namespace(&mut self, decl: &TsModuleDecl) -> Option<(String, usize)> {
        let TsModuleName::Ident(name) = &decl.id else { return None };
        let mut body = decl.body.as_ref()?;
        while let TsNamespaceBody::TsNamespaceDecl(inner) = body {
            body = &inner.body;
        }
        let TsNamespaceBody::TsModuleBlock(block) = body else { return None };
        self.push_scope();
        let items: Vec<crate::check_decl::Hoisted<'_>> = block
            .body
            .iter()
            .filter_map(|item| match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => Some(crate::check_decl::Hoisted::Decl(decl)),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => {
                    Some(crate::check_decl::Hoisted::Decl(&export.decl))
                }
                _ => None,
            })
            .collect();
        self.hoist_all(&items);
        let types = self.scope_types();
        self.pop_scope();
        let index = self.namespaces.len();
        self.namespaces.push(types);
        Some((name.sym.to_string(), index))
    }

    /// The type `namespace.member` names: TS2503 for an unknown namespace, TS2694 for a member it does not have.
    pub(crate) fn qualified_type(&mut self, namespace: &Ident, member: &str, at: rtc_swc::common::Span) -> TypeId {
        let Some(index) = self.lookup_namespace(&namespace.sym) else {
            let message = format!("Cannot find namespace '{}'.", namespace.sym);
            self.report_official(2503, namespace.span, message);
            return well_known::ERROR;
        };
        if let Some(ty) = self.namespaces[index].get(member) {
            return *ty;
        }
        let message = format!("Namespace '{}' has no exported member '{member}'.", namespace.sym);
        self.report(codes::OTHER, at, message);
        if let Some(last) = self.diagnostics.last_mut() {
            last.official = 2694;
        }
        well_known::ERROR
    }

    /// The namespaces a module declares at its top level, exported or not.
    pub(crate) fn module_namespaces(&mut self, module: &rtc_swc::ast::Module) -> Vec<(String, usize, bool)> {
        let mut out = Vec::new();
        for item in &module.body {
            let (decl, exported) = match item {
                ModuleItem::Stmt(Stmt::Decl(Decl::TsModule(decl))) => (decl, false),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
                    Decl::TsModule(decl) => (decl, true),
                    _ => continue,
                },
                _ => continue,
            };
            if let Some((name, index)) = self.namespace(decl) {
                self.declare_namespace(&name, index);
                out.push((name, index, exported));
            }
        }
        out
    }
}

/// The table of namespaces: the types of each one by name.
pub(crate) type Namespaces = Vec<HashMap<String, TypeId>>;
