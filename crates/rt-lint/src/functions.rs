//! The functions of the modules, and what runs when one is called, across the modules of the project.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{Callee, Decl, DefaultDecl, Expr, Function, ModuleDecl, ModuleItem, Pat, Stmt, VarDecl};
use rtc_syntax::walk::{self, Visit};

use crate::module::{Module, bare};
use crate::names::Kind;

/// The code of a name of a module.
#[derive(Clone, Copy, Debug)]
pub enum Piece<'a> {
    Function(&'a Function),
    Expr(&'a Expr),
    Stmt(&'a Stmt),
}

/// A piece of a module at its first level.
#[derive(Clone, Copy, Debug)]
pub struct Top<'a> {
    pub name: Option<&'a str>,
    pub exported: bool,
    pub code: Piece<'a>,
}

impl<'a> Piece<'a> {
    pub fn walk<V: Visit<'a>>(self, visitor: &mut V) {
        match self {
            Self::Function(function) => visitor.function(function),
            Self::Expr(expr) => visitor.expr(expr),
            Self::Stmt(stmt) => visitor.stmt(stmt),
        }
    }

    /// Walks what runs when the piece is called.
    fn walk_body<V: Visit<'a>>(self, visitor: &mut V) {
        match self {
            Self::Function(function) => walk::walk_function(visitor, function),
            Self::Expr(expr) => match bare(expr) {
                Expr::Fn(function) => walk::walk_function(visitor, &function.function),
                function => walk::walk_expr(visitor, function),
            },
            Self::Stmt(_) => {}
        }
    }

    fn is_function(self) -> bool {
        match self {
            Self::Function(_) => true,
            Self::Expr(expr) => matches!(bare(expr), Expr::Arrow(_) | Expr::Fn(_)),
            Self::Stmt(_) => false,
        }
    }
}

fn variables<'a>(var: &'a VarDecl, exported: bool, out: &mut Vec<Top<'a>>) {
    for declarator in &var.decls {
        let name = if let Pat::Ident(name) = &declarator.name { Some(&*name.id.sym) } else { None };
        let init = declarator.init.as_deref();
        out.extend(init.map(|init| Top { name, exported, code: Piece::Expr(init) }));
    }
}

fn declared<'a>(decl: &'a Decl, exported: bool, out: &mut Vec<Top<'a>>) {
    match decl {
        Decl::Fn(f) => out.push(Top { name: Some(&f.ident.sym), exported, code: Piece::Function(&f.function) }),
        Decl::Var(var) => variables(var, exported, out),
        _ => {}
    }
}

/// The functions, the values and the statements at the first level of a module.
pub fn pieces<'a>(module: &Module<'a>) -> Vec<Top<'a>> {
    let mut out = Vec::new();
    for item in &module.ast.body {
        match item {
            ModuleItem::Stmt(Stmt::Decl(decl)) => declared(decl, false, &mut out),
            ModuleItem::Stmt(stmt) => out.push(Top { name: None, exported: false, code: Piece::Stmt(stmt) }),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => declared(&export.decl, true, &mut out),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => {
                out.push(Top { name: Some("default"), exported: true, code: Piece::Expr(&export.expr) });
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                if let DefaultDecl::Fn(f) = &export.decl {
                    out.push(Top { name: Some("default"), exported: true, code: Piece::Function(&f.function) });
                }
            }
            ModuleItem::ModuleDecl(_) => {}
        }
    }
    out
}

/// The place of a function: its module in the list, and its name there.
pub type Name<'a> = (usize, &'a str);

/// The functions of a project, by the module and the name.
pub struct Functions<'m, 'a> {
    pub modules: &'m [Module<'a>],
    places: HashMap<usize, usize>,
    by_name: HashMap<Name<'a>, Piece<'a>>,
}

impl<'m, 'a> Functions<'m, 'a> {
    pub fn of(modules: &'m [Module<'a>]) -> Self {
        let places = modules.iter().enumerate().map(|(at, module)| (module.file.file, at)).collect();
        let mut by_name = HashMap::new();
        for (at, module) in modules.iter().enumerate() {
            for top in pieces(module) {
                if let Some(name) = top.name.filter(|_| top.code.is_function()) {
                    by_name.insert((at, name), top.code);
                }
            }
        }
        Self { modules, places, by_name }
    }

    /// The function of the project an expression names, in the module `at`.
    pub fn named(&self, at: usize, expr: &Expr) -> Option<(Name<'a>, Piece<'a>)> {
        let Expr::Ident(ident) = bare(expr) else { return None };
        let module = &self.modules[at];
        let binding = module.names.binding(ident)?;
        let name = match binding.kind {
            Kind::Import { module: from, name } => (*self.places.get(module.file.imports.get(from)?)?, name?),
            _ if binding.scope == 0 => (at, binding.name),
            _ => return None,
        };
        self.by_name.get(&name).map(|piece| (name, *piece))
    }

    /// The functions that some function of the project calls.
    pub fn called(&self) -> HashSet<Name<'a>> {
        let calls = self.modules.iter().enumerate().flat_map(|(at, module)| {
            module.nodes.exprs.iter().filter_map(move |expr| match expr {
                Expr::Call(call) => match &call.callee {
                    Callee::Expr(callee) => Some(self.named(at, callee)?.0),
                    _ => None,
                },
                _ => None,
            })
        });
        calls.collect()
    }

    /// Walks what runs when a function is called.
    pub fn enter<V: Visit<'a>>(function: Piece<'a>, visitor: &mut V) {
        function.walk_body(visitor);
    }
}
