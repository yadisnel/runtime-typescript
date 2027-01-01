//! The imports of a module: its static imports, the re-exports with a source, the types `import("…")` and the calls of
//! `import("…")`, in the order of the file.

use rtc_swc::ast::{
    CallExpr, Callee, ExportSpecifier, Expr, ImportSpecifier, Lit, Module, ModuleDecl, ModuleExportName, ModuleItem,
    ObjectLit, Prop, PropName, PropOrSpread, Str, TsImportType,
};

use crate::walk::{Visit, type_args, walk_expr, walk_module};

/// Whether an import brings values or only types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportKind {
    /// It runs the module and may bring values.
    Value,
    /// `import type`, `export type`, or every name marked `type`: the module is not run for it.
    Type,
    /// A call of `import("…")`: the module runs the first time that a call asks for it.
    Lazy,
}

/// One import or re-export with a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// The specifier, unescaped.
    pub specifier: String,
    /// The first byte of the specifier's string literal, its quote.
    pub start: u32,
    /// The byte after its closing quote.
    pub end: u32,
    /// Value or type.
    pub kind: ImportKind,
    /// Whether it carries `with { type: "json" }`.
    pub json: bool,
}

/// The imports of a module, in the order of the file.
#[must_use]
pub fn imports(module: &Module) -> Vec<Import> {
    let declared = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(decl)) => {
            let typed = decl.type_only || all_typed(&decl.specifiers);
            Some(import(&decl.src, kind(typed), decl.with.as_deref()))
        }
        ModuleItem::ModuleDecl(ModuleDecl::ExportAll(decl)) => {
            Some(import(&decl.src, kind(decl.type_only), decl.with.as_deref()))
        }
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(decl)) => {
            decl.src.as_deref().map(|src| import(src, kind(decl.type_only), decl.with.as_deref()))
        }
        _ => None,
    });
    let types = import_types(module).into_iter().map(|written| import(&written.arg, ImportKind::Type, None));
    let calls = import_calls(module).into_iter();
    let calls = calls.filter_map(|call| Some(import(import_source(call)?, ImportKind::Lazy, attributes(call))));
    let mut found: Vec<Import> = declared.chain(types).chain(calls).collect();
    found.sort_by_key(|import| import.start);
    found
}

/// The module with the functions that start a server and schedule a job, and their names.
const HTTP: &str = "rt:http";
const SERVE: &str = "serve";
const SCHEDULE: &str = "schedule";
/// The module with the functions that make the results of the cache old, and their names.
const CACHE: &str = "rt:cache";
const CHANGES: [&str; 3] = ["revalidatePath", "revalidateTag", "updateTag"];

/// Whether a module may start servers in its code: it imports `serve` of `rt:http`, or everything that it has.
#[must_use]
pub fn starts_servers(module: &Module) -> bool {
    may_call(module, HTTP, &[SERVE])
}

/// Whether a module may schedule jobs: it imports `schedule` of `rt:http`, or everything that it has.
#[must_use]
pub fn schedules_jobs(module: &Module) -> bool {
    may_call(module, HTTP, &[SCHEDULE])
}

/// Whether a module may make results of the cache old: it imports one of the functions of `rt:cache` that do, or
/// everything that it has.
#[must_use]
pub fn changes_cache(module: &Module) -> bool {
    may_call(module, CACHE, &CHANGES)
}

/// Whether a module brings one of these functions of `library`, or everything that it has, to use it or to export it again:
/// the module that calls the function may import it from this one.
fn may_call(module: &Module, library: &str, functions: &[&str]) -> bool {
    let is_one = |name: &ModuleExportName| match name {
        ModuleExportName::Ident(name) => functions.contains(&&*name.sym),
        ModuleExportName::Str(name) => name.value.as_str().is_some_and(|name| functions.contains(&name)),
    };
    let brings = |specifier: &ImportSpecifier| match specifier {
        ImportSpecifier::Named(named) => {
            let is_function = match &named.imported {
                Some(name) => is_one(name),
                None => functions.contains(&&*named.local.sym),
            };
            !named.is_type_only && is_function
        }
        ImportSpecifier::Namespace(_) => true,
        ImportSpecifier::Default(_) => false,
    };
    let gives = |specifier: &ExportSpecifier| match specifier {
        ExportSpecifier::Named(named) => !named.is_type_only && is_one(&named.orig),
        ExportSpecifier::Namespace(_) => true,
        ExportSpecifier::Default(_) => false,
    };
    let is_library = |source: &Str| source.value.as_str() == Some(library);
    let is_of_library = |decl: &ModuleDecl| match decl {
        ModuleDecl::Import(import) => {
            !import.type_only && is_library(&import.src) && import.specifiers.iter().any(brings)
        }
        ModuleDecl::ExportNamed(export) => {
            !export.type_only && export.src.as_deref().is_some_and(is_library) && export.specifiers.iter().any(gives)
        }
        ModuleDecl::ExportAll(export) => !export.type_only && is_library(&export.src),
        _ => false,
    };
    module.body.iter().any(|item| matches!(item, ModuleItem::ModuleDecl(decl) if is_of_library(decl)))
        || import_calls(module).into_iter().filter_map(import_source).any(is_library)
}

/// The `import("…")`s written in the types of a module, `typeof import("…")` included: imports of types only.
#[must_use]
pub fn import_types(module: &Module) -> Vec<&TsImportType> {
    struct Found<'a>(Vec<&'a TsImportType>);
    impl<'a> Visit<'a> for Found<'a> {
        fn import_type(&mut self, import: &'a TsImportType) {
            self.0.push(import);
            type_args(self, import.type_args.as_deref());
        }
    }
    let mut found = Found(Vec::new());
    walk_module(&mut found, module);
    found.0
}

/// The calls of `import()` in a module, those with a computed path included.
#[must_use]
pub fn import_calls(module: &Module) -> Vec<&CallExpr> {
    struct Found<'a>(Vec<&'a CallExpr>);
    impl<'a> Visit<'a> for Found<'a> {
        fn expr(&mut self, expr: &'a Expr) {
            if let Expr::Call(call) = expr
                && matches!(call.callee, Callee::Import(_))
            {
                self.0.push(call);
            }
            walk_expr(self, expr);
        }
    }
    let mut found = Found(Vec::new());
    walk_module(&mut found, module);
    found.0
}

/// The text of `import("…")` that names its module; none for another call and for a computed path.
#[must_use]
pub fn import_source(call: &CallExpr) -> Option<&Str> {
    let mut path = &*call.args.first().filter(|path| path.spread.is_none())?.expr;
    while let Expr::Paren(paren) = path {
        path = &paren.expr;
    }
    match (&call.callee, path) {
        (Callee::Import(_), Expr::Lit(Lit::Str(source))) => Some(source),
        _ => None,
    }
}

/// `{ type: "json" }` of `import("…", { with: { type: "json" } })`.
fn attributes(call: &CallExpr) -> Option<&ObjectLit> {
    let Expr::Object(options) = &*call.args.get(1)?.expr else { return None };
    options.props.iter().find_map(|prop| {
        let PropOrSpread::Prop(prop) = prop else { return None };
        let Prop::KeyValue(pair) = &**prop else { return None };
        match &*pair.value {
            Expr::Object(with) if is_named(&pair.key, "with") => Some(with),
            _ => None,
        }
    })
}

const fn kind(is_typed: bool) -> ImportKind {
    if is_typed { ImportKind::Type } else { ImportKind::Value }
}

/// Whether an import lists names and marks every one `type`.
fn all_typed(specifiers: &[ImportSpecifier]) -> bool {
    !specifiers.is_empty()
        && specifiers.iter().all(|s| matches!(s, ImportSpecifier::Named(named) if named.is_type_only))
}

/// The import of a source string.
fn import(src: &Str, kind: ImportKind, with: Option<&ObjectLit>) -> Import {
    Import {
        specifier: src.value.to_string_lossy().into_owned(),
        start: crate::parse::offset(src.span.lo),
        end: crate::parse::offset(src.span.hi),
        kind,
        json: with.is_some_and(is_json),
    }
}

/// Whether import attributes hold `type: "json"`, the key written as a name or a string.
fn is_json(with: &ObjectLit) -> bool {
    with.props.iter().any(|prop| {
        let PropOrSpread::Prop(prop) = prop else { return false };
        let Prop::KeyValue(pair) = &**prop else { return false };
        is_named(&pair.key, "type")
            && matches!(&*pair.value, Expr::Lit(Lit::Str(value)) if value.value.as_str() == Some("json"))
    })
}

/// Whether `key` is `name`, written as a name or as a text.
fn is_named(key: &PropName, name: &str) -> bool {
    match key {
        PropName::Ident(key) => key.sym.as_str() == name,
        PropName::Str(key) => key.value.as_str() == Some(name),
        _ => false,
    }
}
