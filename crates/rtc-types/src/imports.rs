//! Imported names and the module's own declarations: a name a module imports and declares itself
//! with the same meaning, value or type, is TS2440 at the import; with different meanings the two merge, as an
//! imported interface and a local `const` of the same name do.

use rtc_swc::ast::{Decl, DefaultDecl, Module, ModuleDecl, ModuleItem, Stmt};
use rtc_swc::common::Span;

use crate::binder::Checker;

/// A name an import binds: where, the value symbol it declares if any, and what the export it names is.
#[derive(Clone, Debug)]
pub(crate) struct ImportedName {
    file: usize,
    name: String,
    span: Span,
    /// Where the name it binds is written.
    local: Span,
    symbol: Option<usize>,
    meaning: Meaning,
}

/// What a name means: a value, a type, or both (a class, an enum).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Meaning {
    value: bool,
    ty: bool,
}

impl Meaning {
    fn overlaps(self, other: Meaning) -> bool {
        (self.value && other.value) || (self.ty && other.ty)
    }
}

/// What a top-level declaration of a module means, by name.
fn declared_meanings(module: &Module) -> Vec<(String, Meaning)> {
    let mut out = Vec::new();
    let value = Meaning { value: true, ty: false };
    let ty = Meaning { value: false, ty: true };
    let both = Meaning { value: true, ty: true };
    for item in &module.body {
        let decl = match item {
            ModuleItem::Stmt(Stmt::Decl(decl)) => decl,
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                match &export.decl {
                    DefaultDecl::Class(c) => out.extend(c.ident.as_ref().map(|i| (i.sym.to_string(), both))),
                    DefaultDecl::Fn(f) => out.extend(f.ident.as_ref().map(|i| (i.sym.to_string(), value))),
                    DefaultDecl::TsInterfaceDecl(i) => out.push((i.id.sym.to_string(), ty)),
                }
                continue;
            }
            _ => continue,
        };
        match decl {
            Decl::Class(c) => out.push((c.ident.sym.to_string(), both)),
            Decl::Fn(f) => out.push((f.ident.sym.to_string(), value)),
            Decl::Var(var) => {
                for declarator in &var.decls {
                    let mut names = Vec::new();
                    crate::patterns::pattern_names(&declarator.name, &mut names);
                    out.extend(names.into_iter().map(|(name, _)| (name, value)));
                }
            }
            Decl::TsInterface(i) => out.push((i.id.sym.to_string(), ty)),
            Decl::TsTypeAlias(a) => out.push((a.id.sym.to_string(), ty)),
            Decl::TsEnum(e) => out.push((e.id.sym.to_string(), both)),
            _ => {}
        }
    }
    out
}

impl Checker {
    /// Records a name an import binds, with the value symbol it declared and whether the export is a value and a
    /// type.
    pub(crate) fn record_import(&mut self, local: &rtc_swc::ast::Ident, symbol: Option<usize>, value: bool, ty: bool) {
        self.declared.imported.push(ImportedName {
            file: self.file,
            name: local.sym.to_string(),
            span: local.span,
            local: local.span,
            symbol,
            meaning: Meaning { value, ty },
        });
    }

    /// Where the conflicts of the last import recorded are reported: its whole specifier (`a as b`).
    pub(crate) fn place_import(&mut self, at: Span) {
        if let Some(last) = self.declared.imported.last_mut() {
            last.span = at;
        }
    }

    /// Whether an import of the module being checked binds `name`.
    pub(crate) fn imports_name(&self, name: &str) -> bool {
        self.declared.imported.iter().any(|i| i.file == self.file && i.name == name)
    }

    /// Whether `symbol` is the value an import declared: a local declaration of the name replaces it, and the
    /// conflict is reported at the import (TS2440).
    pub(crate) fn is_imported_symbol(&self, symbol: usize) -> bool {
        self.declared.imported.iter().any(|i| i.symbol == Some(symbol))
    }

    /// Gives the names this module imports from an `export * as name from "m"` the object of `m`, whose values have
    /// their types once `m` is checked, before this module is.
    pub(crate) fn type_namespace_imports(&mut self) {
        let file = self.file;
        let symbols: Vec<usize> =
            self.declared.imported.iter().filter(|i| i.file == file).filter_map(|i| i.symbol).collect();
        for symbol in symbols {
            // A read of an imported name reads the symbol it is an alias of; `import * as` has none.
            let exported = self.symbols[symbol].alias.unwrap_or(symbol);
            if let Some(module) = self.declared.namespace_exports.get(&exported).copied() {
                let ty = self.namespace_type(module);
                self.symbols[exported].ty = ty;
                self.symbols[symbol].ty = ty;
            }
        }
    }

    /// TS2300 at each name that several imports of the module bind.
    fn check_repeated_imports(&mut self) {
        let own: Vec<(String, Span)> =
            self.declared.imported.iter().filter(|i| i.file == self.file).map(|i| (i.name.clone(), i.local)).collect();
        for (name, at) in &own {
            if own.iter().any(|(other, place)| other == name && place != at) {
                self.report_official(2300, *at, format!("Duplicate identifier '{name}'."));
            }
        }
    }

    /// TS2440 at each import of the module a declaration of its own conflicts with.
    pub(crate) fn check_import_conflicts(&mut self, module: &Module) {
        let declared = declared_meanings(module);
        let file = self.file;
        let conflicts: Vec<(String, Span)> = self
            .declared
            .imported
            .iter()
            .filter(|i| i.file == file)
            .filter(|i| declared.iter().any(|(name, meaning)| *name == i.name && meaning.overlaps(i.meaning)))
            .map(|i| (i.name.clone(), i.span))
            .collect();
        self.check_repeated_imports();
        for (name, span) in conflicts {
            let message = format!("Import declaration conflicts with local declaration of '{name}'.");
            self.report_official(2440, span, message);
        }
    }
}
