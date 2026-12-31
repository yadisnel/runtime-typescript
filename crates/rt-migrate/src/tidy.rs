//! What a converted file no longer needs: the routers without routes, the imports of what it does not name any more, and
//! the variable of the port.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{Decl, Expr, ImportDecl, ImportSpecifier, ModuleDecl, ModuleItem, Pat, Stmt};

use crate::File;
use crate::edits::{Edits, range, text_of};
use crate::source::{read, words};

/// How many times removing something may leave something else without use.
const PASSES: usize = 8;

/// The text of `file` without the declarations of `spare` that nothing names, and without the imports that it no longer
/// uses, those of `unused` aside, which it never used.
pub fn tidy(file: File, spare: &HashSet<String>, unused: &HashSet<String>) -> File {
    let mut file = file;
    for _ in 0..PASSES {
        let Some(text) = pass(&file, spare, unused) else { break };
        file = File { path: file.path, text };
    }
    let text = format!("{}\n", closed_up(file.text.trim_matches('\n')));
    File { path: file.path, text }
}

fn local(specifier: &ImportSpecifier) -> String {
    match specifier {
        ImportSpecifier::Named(own) => own.local.sym.to_string(),
        ImportSpecifier::Default(own) => own.local.sym.to_string(),
        ImportSpecifier::Namespace(own) => own.local.sym.to_string(),
    }
}

/// The text of a specifier.
pub fn written<'t>(text: &'t str, specifier: &ImportSpecifier) -> &'t str {
    match specifier {
        ImportSpecifier::Named(own) => text_of(text, &own.span),
        ImportSpecifier::Default(own) => text_of(text, &own.span),
        ImportSpecifier::Namespace(own) => text_of(text, &own.span),
    }
}

/// The names of the imports that `file` does not use.
pub fn unused_imports(file: &File) -> HashSet<String> {
    let Some(read) = read(file) else { return HashSet::new() };
    let words = words(read.text, &read.ast, &read.comments);
    let names = read.ast.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(import.specifiers.iter().map(local)),
        _ => None,
    });
    names.flatten().filter(|name| words.get(name) == Some(&1)).collect()
}

/// One pass; nothing when nothing is left to take out.
fn pass(file: &File, spare: &HashSet<String>, unused: &HashSet<String>) -> Option<String> {
    let read = read(file)?;
    let words = words(read.text, &read.ast, &read.comments);
    let by_default =
        |name: &str| read.ast.body.iter().any(|item| exported_by_default(item).is_some_and(|other| other == name));
    let is_spare = |name: &str| spare.contains(name) && words.get(name) == Some(&(1 + usize::from(by_default(name))));
    let mut edits = Edits::default();
    let mut has_change = false;
    for item in &read.ast.body {
        if let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item {
            let Some(rest) = import_left(import, &words, unused, read.text) else { continue };
            has_change = true;
            if rest.is_empty() {
                edits.remove(read.text, range(item));
            } else {
                edits.replace(range(item), rest);
            }
        } else if declared_name(item).or_else(|| exported_by_default(item)).is_some_and(|name| is_spare(&name)) {
            has_change = true;
            edits.remove(read.text, range(item));
        }
    }
    has_change.then(|| edits.made(read.text, 0..read.text.len())).flatten()
}

/// At most one empty line together.
fn closed_up(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut empty = 0;
    for line in text.split_inclusive('\n') {
        empty = if line.trim().is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            out.push_str(line);
        }
    }
    out
}

fn exported_by_default(item: &ModuleItem) -> Option<String> {
    let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) = item else { return None };
    if let Expr::Ident(name) = export.expr.as_ref() { Some(name.sym.to_string()) } else { None }
}

/// The name of a declaration of one variable, or of a type that the file does not export.
fn declared_name(item: &ModuleItem) -> Option<String> {
    if let Some(name) = own_type(item) {
        return Some(name);
    }
    let (ModuleItem::Stmt(Stmt::Decl(Decl::Var(own)))
    | ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(rtc_swc::ast::ExportDecl { decl: Decl::Var(own), .. }))) = item
    else {
        return None;
    };
    let [declarator] = own.decls.as_slice() else { return None };
    if let Pat::Ident(name) = &declarator.name { Some(name.sym.to_string()) } else { None }
}

/// The name of a type that the file declares and does not export.
pub fn own_type(item: &ModuleItem) -> Option<String> {
    match item {
        ModuleItem::Stmt(Stmt::Decl(Decl::TsTypeAlias(own))) => Some(own.id.sym.to_string()),
        ModuleItem::Stmt(Stmt::Decl(Decl::TsInterface(own))) => Some(own.id.sym.to_string()),
        _ => None,
    }
}

/// The import with only what the file uses, with no text when it is none of it; nothing when it does not change.
pub fn import_left(
    import: &ImportDecl,
    words: &HashMap<String, usize>,
    unused: &HashSet<String>,
    text: &str,
) -> Option<String> {
    let is_used = |specifier: &&ImportSpecifier| {
        let name = local(specifier);
        words.get(&name) != Some(&1) || unused.contains(&name)
    };
    let kept: Vec<&ImportSpecifier> = import.specifiers.iter().filter(is_used).collect();
    if kept.len() == import.specifiers.len() {
        return None;
    }
    if kept.is_empty() {
        return Some(String::new());
    }
    let (named, whole): (Vec<&ImportSpecifier>, Vec<_>) =
        kept.into_iter().partition(|own| matches!(own, ImportSpecifier::Named(_)));
    let named: Vec<&str> = named.into_iter().map(|own| written(text, own)).collect();
    let list = (!named.is_empty()).then(|| format!("{{ {} }}", named.join(", ")));
    let parts: Vec<String> = whole.into_iter().map(|own| written(text, own).to_owned()).chain(list).collect();
    let kind = if import.type_only { "type " } else { "" };
    let source = text_of(text, import.src.as_ref());
    Some(format!("import {kind}{} from {source};", parts.join(", ")))
}

/// Whether a file does something when it starts, besides declaring its names.
pub fn does_something(file: &File) -> bool {
    let is_statement = |item: &ModuleItem| matches!(item, ModuleItem::Stmt(stmt) if !matches!(stmt, Stmt::Decl(_)));
    read(file).is_none_or(|read| read.ast.body.iter().any(is_statement))
}

/// Whether nothing is in a file but comments.
pub fn is_empty(file: &File) -> bool {
    read(file).is_some_and(|read| read.ast.body.is_empty())
}
