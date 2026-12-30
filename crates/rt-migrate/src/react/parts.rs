//! The parts of a file of Next.js: its functions, its settings and the rest of what it declares.

use std::ops::Range;

use rtc_swc::ast::{
    ArrowExpr, Decl, DefaultDecl, Expr, Function, Lit, Module, ModuleDecl, ModuleItem, Pat, Stmt, TsTypeAnn, VarDecl,
    VarDeclKind,
};

use super::server::Func;
use super::values::peeled;
use crate::edits::range;

/// How a file exports a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    No,
    Named,
    Default,
}

/// What a part is.
pub enum Value<'a> {
    Function(&'a Function),
    Arrow(&'a ArrowExpr),
    Expr(&'a Expr),
    /// A type, a class, several variables or a statement.
    Other,
}

/// A part of a file.
pub struct Part<'a> {
    pub item: &'a ModuleItem,
    /// Its name; empty for one without it.
    pub name: String,
    /// The place of its name.
    pub named: Option<Range<usize>>,
    /// The type written for a variable.
    pub annotation: Option<&'a TsTypeAnn>,
    /// The place of a function and of the type that `satisfies` gives it.
    pub checked: Option<Range<usize>>,
    pub export: Export,
    pub value: Value<'a>,
    /// Whether the file exports it by default, there or in a line of its own.
    pub is_default: bool,
}

/// The parts of a module, without its directive and what it imports.
pub fn parts(ast: &Module) -> Vec<Part<'_>> {
    let by_default = ast.body.iter().find_map(name_by_default);
    let skipped = usize::from(super::names::directive(ast).is_some());
    let mut all: Vec<Part<'_>> = ast.body.iter().skip(skipped).filter_map(part).collect();
    for part in &mut all {
        part.is_default = part.export == Export::Default
            || !part.name.is_empty() && by_default.as_deref() == Some(part.name.as_str());
    }
    all
}

/// The name in `export default name`.
fn name_by_default(item: &ModuleItem) -> Option<String> {
    let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(own)) = item else { return None };
    if let Expr::Ident(name) = peeled(&own.expr) { Some(name.sym.to_string()) } else { None }
}

fn part(item: &ModuleItem) -> Option<Part<'_>> {
    match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some(declared(item, decl, Export::No)),
        ModuleItem::Stmt(_) => Some(other(item, Export::No)),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(own)) => Some(declared(item, &own.decl, Export::Named)),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(own)) => {
            let DefaultDecl::Fn(function) = &own.decl else { return Some(other(item, Export::Default)) };
            let name = function.ident.as_ref();
            Some(Part {
                name: name.map(|name| name.sym.to_string()).unwrap_or_default(),
                named: name.map(range),
                value: Value::Function(&function.function),
                ..other(item, Export::Default)
            })
        }
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(own)) => match peeled(&own.expr) {
            // The part is where the name is declared.
            Expr::Ident(_) => None,
            value => Some(Part { value: of_expr(value), ..other(item, Export::Default) }),
        },
        ModuleItem::ModuleDecl(_) => None,
    }
}

fn other(item: &ModuleItem, export: Export) -> Part<'_> {
    Part {
        item,
        name: String::new(),
        named: None,
        annotation: None,
        checked: None,
        export,
        value: Value::Other,
        is_default: false,
    }
}

fn of_expr(value: &Expr) -> Value<'_> {
    if let Expr::Arrow(arrow) = value { Value::Arrow(arrow) } else { Value::Expr(value) }
}

fn declared<'a>(item: &'a ModuleItem, decl: &'a Decl, export: Export) -> Part<'a> {
    let whole = other(item, export);
    match decl {
        Decl::Fn(own) => Part {
            name: own.ident.sym.to_string(),
            named: Some(range(&own.ident)),
            value: Value::Function(&own.function),
            ..whole
        },
        Decl::Class(own) => Part { name: own.ident.sym.to_string(), ..whole },
        Decl::TsInterface(own) => Part { name: own.id.sym.to_string(), ..whole },
        Decl::TsTypeAlias(own) => Part { name: own.id.sym.to_string(), ..whole },
        Decl::Var(own) => variable(own, whole),
        _ => whole,
    }
}

fn variable<'a>(var: &'a VarDecl, whole: Part<'a>) -> Part<'a> {
    let [declarator] = var.decls.as_slice() else { return whole };
    let (Pat::Ident(name), Some(value)) = (&declarator.name, declarator.init.as_deref()) else { return whole };
    let checked = if let Expr::TsSatisfies(own) = peeled(value) { Some(peeled(&own.expr)) } else { None };
    let checked = checked.filter(|own| matches!(own, Expr::Arrow(_)));
    Part {
        name: name.sym.to_string(),
        // The pattern of a variable has its type too.
        named: Some(range(&declarator.name).start..range(&declarator.name).start + name.sym.len()),
        annotation: name.type_ann.as_deref(),
        checked: checked.map(|_| range(value)),
        value: match var.kind {
            VarDeclKind::Const => of_expr(checked.unwrap_or_else(|| peeled(value))),
            _ => Value::Other,
        },
        ..whole
    }
}

impl<'a> Part<'a> {
    pub fn at(&self) -> Range<usize> {
        range(self.item)
    }

    /// The function that it is.
    pub fn function(&self, text: &str) -> Option<Func<'a>> {
        match self.value {
            Value::Function(own) => {
                // The name goes before the parameters, and so do those of its types.
                let start = own.type_params.as_deref().map(|own| range(own).end);
                let start = start.or_else(|| self.named.as_ref().map(|at| at.end)).unwrap_or(self.at().start);
                Func::declared(text, own, start)
            }
            Value::Arrow(own) => Func::arrow(text, own),
            Value::Expr(_) | Value::Other => None,
        }
    }

    /// How the report calls it.
    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return format!("`{}`", self.name);
        }
        if self.is_default { "what it exports by default".to_owned() } else { "a statement".to_owned() }
    }

    /// The text of a setting: that of a text without its quotes, or the one of any other literal.
    pub fn setting(&self, text: &str) -> Option<String> {
        let Value::Expr(Expr::Lit(own)) = self.value else { return None };
        Some(match own {
            Lit::Str(own) => own.value.to_string_lossy().into_owned(),
            own => text.get(range(own))?.to_owned(),
        })
    }
}
