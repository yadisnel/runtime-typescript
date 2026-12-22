//! The imports of a module (006 data model, `imports`): its static imports, the re-exports with a source and the types
//! `import("…")`, in the order of the file. Calls to `import()`, which only island code may hold (003 FR-021), join the
//! list with 043 T005, which brings SWC's visitors (D-059).

use rtc_swc::ast::{
    Expr, ImportSpecifier, Lit, Module, ModuleDecl, ModuleItem, ObjectLit, Prop, PropName, PropOrSpread, Str,
    TsImportType,
};

use crate::walk::{Visit, type_args, walk_module};

/// Whether an import brings values or only types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportKind {
    /// It runs the module and may bring values.
    Value,
    /// `import type`, `export type`, or every name marked `type`: the module is not run for it.
    Type,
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
            Some(import(&decl.src, typed, decl.with.as_deref()))
        }
        ModuleItem::ModuleDecl(ModuleDecl::ExportAll(decl)) => {
            Some(import(&decl.src, decl.type_only, decl.with.as_deref()))
        }
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(decl)) => {
            decl.src.as_deref().map(|src| import(src, decl.type_only, decl.with.as_deref()))
        }
        _ => None,
    });
    let types = import_types(module).into_iter().map(|written| import(&written.arg, true, None));
    let mut found: Vec<Import> = declared.chain(types).collect();
    found.sort_by_key(|import| import.start);
    found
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

/// Whether an import lists names and marks every one `type`.
fn all_typed(specifiers: &[ImportSpecifier]) -> bool {
    !specifiers.is_empty()
        && specifiers.iter().all(|s| matches!(s, ImportSpecifier::Named(named) if named.is_type_only))
}

/// The import of a source string.
fn import(src: &Str, typed: bool, with: Option<&ObjectLit>) -> Import {
    Import {
        specifier: src.value.to_string_lossy().into_owned(),
        start: crate::parse::offset(src.span.lo),
        end: crate::parse::offset(src.span.hi),
        kind: if typed { ImportKind::Type } else { ImportKind::Value },
        json: with.is_some_and(is_json),
    }
}

/// Whether import attributes hold `type: "json"`, the key written as a name or a string.
fn is_json(with: &ObjectLit) -> bool {
    with.props.iter().any(|prop| {
        let PropOrSpread::Prop(prop) = prop else { return false };
        let Prop::KeyValue(pair) = &**prop else { return false };
        let key = match &pair.key {
            PropName::Ident(name) => name.sym.as_str() == "type",
            PropName::Str(name) => name.value.as_str() == Some("type"),
            _ => false,
        };
        key && matches!(&*pair.value, Expr::Lit(Lit::Str(value)) if value.value.as_str() == Some("json"))
    })
}
