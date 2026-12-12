//! The modules of a program (007 T005, FR-009): each module's scope, its exports, and its imports resolved among
//! the program's files, as the official compiler links them with `moduleResolution: "bundler"`.

use std::collections::HashMap;

use rtc_swc::ast::{
    Decl, DefaultDecl, ExportSpecifier, ImportDecl, ImportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem,
};
use rtc_swc::common::Spanned;

use crate::binder::{Checker, Scope, SymbolKind};
use crate::codes;
use crate::intern::{Property, Type, TypeId, well_known};

/// What a module exports under one name.
#[derive(Clone, Debug)]
pub(crate) enum Export {
    /// A declaration of the module: its value symbol, its type, or both.
    Local {
        /// The symbol of the value, if the name has one.
        value: Option<usize>,
        /// The type, if the name has one.
        ty: Option<TypeId>,
    },
    /// A name another module exports, re-exported.
    From {
        /// The module it comes from.
        module: usize,
        /// Its name there.
        name: String,
    },
}

/// One module of the program.
#[derive(Debug, Default)]
pub(crate) struct ModuleInfo {
    /// Its path, relative to the project's `src`, with `/` between folders.
    pub name: String,
    /// Its scope, kept between the passes.
    pub scope: Option<Scope>,
    /// Its exports by name.
    pub exports: HashMap<String, Export>,
    /// The modules it re-exports with `export * from`.
    pub star: Vec<usize>,
}

/// The value and the type a module exports under a name, after re-exports.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Resolved {
    pub value: Option<usize>,
    pub ty: Option<TypeId>,
}

/// The extensions an import without one may name, in the order the official compiler tries them.
const EXTENSIONS: [&str; 4] = ["", ".ts", ".tsx", "/index.ts"];

/// The module `specifier` names from the module named `from`, among `names`: relative specifiers only, with or
/// without an extension, a `.js` one standing for `.ts`.
pub(crate) fn resolve_specifier(names: &[String], from: &str, specifier: &str) -> Option<usize> {
    if !(specifier.starts_with("./") || specifier.starts_with("../") || specifier.starts_with('/')) {
        return None;
    }
    let mut parts: Vec<&str> = if specifier.starts_with('/') {
        Vec::new()
    } else {
        from.split('/').collect::<Vec<_>>().split_last().map(|(_, dir)| dir.to_vec()).unwrap_or_default()
    };
    for part in specifier.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    let stem = joined.strip_suffix(".js").map_or_else(|| joined.clone(), |s| format!("{s}.ts"));
    for base in [&stem, &joined] {
        for extension in EXTENSIONS {
            let candidate = format!("{base}{extension}");
            if let Some(index) = names.iter().position(|n| n.trim_start_matches('/') == candidate) {
                return Some(index);
            }
        }
    }
    None
}

impl Checker {
    /// Records what `module` (the module being checked) exports.
    pub fn collect_exports(&mut self, index: usize, module: &Module) {
        let module_names: Vec<String> = self.modules.iter().map(|m| m.name.clone()).collect();
        let from = module_names[index].clone();
        for item in &module.body {
            let ModuleItem::ModuleDecl(decl) = item else { continue };
            match decl {
                ModuleDecl::ExportDecl(export) => {
                    for (name, value, ty) in self.declared_names(&export.decl) {
                        self.modules[index].exports.insert(name, Export::Local { value, ty });
                    }
                }
                ModuleDecl::ExportDefaultExpr(_) | ModuleDecl::ExportDefaultDecl(_) => {
                    let ty = match decl {
                        ModuleDecl::ExportDefaultDecl(d) => match &d.decl {
                            DefaultDecl::TsInterfaceDecl(i) => self.lookup_type_name(&i.id.sym),
                            _ => None,
                        },
                        _ => None,
                    };
                    let value = (ty.is_none()).then(|| self.default_symbol());
                    self.modules[index].exports.insert("default".to_owned(), Export::Local { value, ty });
                }
                ModuleDecl::ExportNamed(named) => {
                    let source = named.src.as_ref().map(|s| s.value.to_string_lossy().into_owned());
                    let target = source.as_deref().and_then(|s| resolve_specifier(&module_names, &from, s));
                    for listed in &named.specifiers {
                        let ExportSpecifier::Named(spec) = listed else { continue };
                        let orig = export_name(&spec.orig);
                        let exported = spec.exported.as_ref().map_or_else(|| orig.clone(), export_name);
                        let export = match (&source, target) {
                            (Some(_), Some(module)) => Export::From { module, name: orig },
                            (Some(_), None) => Export::Local { value: None, ty: Some(well_known::ERROR) },
                            (None, _) => {
                                let value = self.lookup(&orig);
                                let ty = self.lookup_type_name(&orig);
                                Export::Local { value, ty }
                            }
                        };
                        self.modules[index].exports.insert(exported, export);
                    }
                }
                ModuleDecl::ExportAll(all) => {
                    let source = all.src.value.to_string_lossy().into_owned();
                    if let Some(module) = resolve_specifier(&module_names, &from, &source) {
                        self.modules[index].star.push(module);
                    }
                }
                _ => {}
            }
        }
    }

    /// A symbol for the default export of an expression, whose type the error type stands for until it is checked.
    fn default_symbol(&mut self) -> usize {
        let index = self.declare("*default*", well_known::ERROR, SymbolKind::Const, rtc_swc::common::DUMMY_SP);
        self.symbols[index].reached = true;
        self.symbols[index].assigned = true;
        index
    }

    /// The names a declaration binds: each with its value symbol and its type.
    fn declared_names(&self, decl: &Decl) -> Vec<(String, Option<usize>, Option<TypeId>)> {
        let mut out = Vec::new();
        match decl {
            Decl::Fn(f) => out.push((f.ident.sym.to_string(), self.lookup(&f.ident.sym), None)),
            Decl::Var(var) => {
                for declarator in &var.decls {
                    let mut names = Vec::new();
                    crate::patterns::pattern_names(&declarator.name, &mut names);
                    for (name, _) in names {
                        out.push((name.clone(), self.lookup(&name), None));
                    }
                }
            }
            Decl::TsTypeAlias(alias) => {
                out.push((alias.id.sym.to_string(), None, self.lookup_type_name(&alias.id.sym)));
            }
            Decl::TsInterface(i) => out.push((i.id.sym.to_string(), None, self.lookup_type_name(&i.id.sym))),
            _ => {}
        }
        out
    }

    /// The value and type `module` exports under `name`, following re-exports; `None` when it exports no such name.
    pub fn exported(&self, module: usize, name: &str, depth: usize) -> Option<Resolved> {
        if depth > self.modules.len() {
            return None;
        }
        match self.modules[module].exports.get(name) {
            Some(Export::Local { value, ty }) => Some(Resolved { value: *value, ty: *ty }),
            Some(Export::From { module, name }) => self.exported(*module, name, depth + 1),
            None if name == "default" => None,
            None => self.modules[module].star.iter().find_map(|m| self.exported(*m, name, depth + 1)),
        }
    }

    /// Binds the names an import declaration brings into the module being checked: TS2307 for a module that is not
    /// in the program, TS2305 for a name it does not export.
    pub fn bind_import(&mut self, import: &ImportDecl) {
        let module_names: Vec<String> = self.modules.iter().map(|m| m.name.clone()).collect();
        let module_name = import.src.value.to_string_lossy().into_owned();
        let target = resolve_specifier(&module_names, &module_names[self.file], &module_name);
        if target.is_none() {
            let message = format!("Cannot find module '{module_name}' or its corresponding type declarations.");
            self.report(codes::OTHER, import.src.span, message);
        }
        for specifier_node in &import.specifiers {
            match specifier_node {
                ImportSpecifier::Named(named) => {
                    let imported = named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), export_name);
                    let found = target.map(|m| self.exported(m, &imported, 0));
                    if let Some(None) = found {
                        let message = format!("Module '\"{module_name}\"' has no exported member '{imported}'.");
                        let at = named.imported.as_ref().map_or(named.local.span, Spanned::span);
                        self.report(codes::OTHER, at, message);
                    }
                    self.bind_imported(&named.local, found.flatten());
                }
                ImportSpecifier::Default(default) => {
                    let found = target.map(|m| self.exported(m, "default", 0));
                    if let Some(None) = found {
                        let message = format!("Module '\"{module_name}\"' has no default export.");
                        self.report(codes::OTHER, default.local.span, message);
                    }
                    self.bind_imported(&default.local, found.flatten());
                }
                ImportSpecifier::Namespace(namespace) => {
                    let ty = target.map_or(well_known::ERROR, |m| self.namespace_type(m));
                    self.bind_imported(&namespace.local, Some(Resolved { value: None, ty: None }));
                    if let Some(index) = self.lookup_local(&namespace.local.sym) {
                        self.symbols[index].ty = ty;
                    }
                }
            }
        }
    }

    fn bind_imported(&mut self, local: &rtc_swc::ast::Ident, found: Option<Resolved>) {
        let found = found.unwrap_or(Resolved { value: None, ty: Some(well_known::ERROR) });
        let ty = found.value.map_or(well_known::ERROR, |v| self.symbols[v].ty);
        let index = self.declare(&local.sym, ty, SymbolKind::Const, local.span);
        self.symbols[index].reached = true;
        self.symbols[index].assigned = true;
        self.symbols[index].alias = found.value;
        if let Some(ty) = found.ty {
            self.declare_type(&local.sym, ty);
        }
    }

    /// The type of `import * as ns`: an object of the module's exported values.
    fn namespace_type(&mut self, module: usize) -> TypeId {
        let names: Vec<String> = self.modules[module].exports.keys().cloned().collect();
        let mut properties: Vec<Property> = names
            .into_iter()
            .filter_map(|name| {
                let value = self.exported(module, &name, 0)?.value?;
                Some(Property { name, ty: self.symbols[value].ty, optional: false, readonly: true })
            })
            .collect();
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        self.types.intern(Type::Object { properties, calls: Vec::new() })
    }

    /// Opens the scope of module `index` for checking: the one its hoisting filled.
    pub fn enter_module(&mut self, index: usize) {
        self.file = index;
        let scope = self.modules[index].scope.take().unwrap_or_default();
        self.scopes = vec![scope];
    }

    /// Keeps the scope of the module being checked for a later pass.
    pub fn leave_module(&mut self) {
        let scope = self.scopes.drain(..).next().unwrap_or_default();
        self.modules[self.file].scope = Some(scope);
        self.scopes = vec![Scope::default()];
    }
}

/// The text of an export or import name.
fn export_name(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(ident) => ident.sym.to_string(),
        ModuleExportName::Str(s) => s.value.to_string_lossy().into_owned(),
    }
}

/// The import declaration `item` holds, if it is one.
pub(crate) fn as_import(item: &ModuleItem) -> Option<&ImportDecl> {
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(import),
        _ => None,
    }
}
