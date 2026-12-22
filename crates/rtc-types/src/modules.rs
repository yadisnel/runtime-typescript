//! The modules of a program (007 T005, FR-009): each module's scope, its exports, and its imports resolved among
//! the program's files, as the official compiler links them with `moduleResolution: "bundler"`.

use std::collections::HashMap;

use rtc_swc::ast::{
    Decl, DefaultDecl, ExportSpecifier, ImportDecl, ImportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem,
};
use rtc_swc::common::{Span, Spanned};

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
        /// Whether it is re-exported with `export type`, as a type only.
        type_only: bool,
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
    /// The modules it re-exports with `export type * from`, as types only.
    pub type_star: Vec<usize>,
    /// The modules it imports or re-exports from.
    pub imports: Vec<usize>,
    /// The namespaces it exports, by name, with their index in the table of namespaces.
    pub namespaces: HashMap<String, usize>,
    /// The names its export lists rename: the local name of each exported one.
    pub local_names: HashMap<String, String>,
    /// Whether it exports with `export =`.
    pub export_assignment: bool,
    /// Its source text, from which messages quote what they name (a computed key, `[1 + 1]`).
    pub text: String,
}

/// The value and the type a module exports under a name, after re-exports.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Resolved {
    pub value: Option<usize>,
    pub ty: Option<TypeId>,
    /// Whether the name has a value that an `export type` on the way left out: reading it is TS1362.
    pub type_only_value: bool,
}

/// What a name resolves to through an `export type`: its type, and no value to read.
fn as_type_only(found: Resolved) -> Resolved {
    Resolved { value: None, type_only_value: found.value.is_some() || found.type_only_value, ..found }
}

/// The extensions an import without one may name, in the order the official compiler tries them.
const EXTENSIONS: [&str; 4] = ["", ".ts", ".tsx", "/index.ts"];

/// The module `specifier` names from the module named `from`, among `names`: relative specifiers only, with or
/// without an extension, a `.js` one standing for `.ts`.
pub(crate) fn resolve_specifier(names: &[String], from: &str, specifier: &str) -> Option<usize> {
    // A path from the root of the file system (`/lib/values`) is outside the project, as the official compiler
    // reads it.
    if specifier.starts_with('/') {
        return None;
    }
    if !(specifier.starts_with("./") || specifier.starts_with("../")) {
        // A module of the standard library (`rt:ui/jsx-runtime`) is the program's file of that name; any other bare
        // name is a package, which the official compiler looks for in `node_modules` and never in the program.
        if !specifier.starts_with("rt:") {
            return None;
        }
        return names.iter().position(|n| [".d.ts", ".ts", ".tsx"].iter().any(|e| *n == format!("{specifier}{e}")));
    }
    let mut parts: Vec<&str> =
        from.split('/').collect::<Vec<_>>().split_last().map(|(_, dir)| dir.to_vec()).unwrap_or_default();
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
            // A program may name its files from the root (`/a.ts`): both sides are compared without it.
            let candidate = format!("{base}{extension}");
            let candidate = candidate.trim_start_matches('/');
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
        self.check_default_exports(module);
        for item in &module.body {
            let ModuleItem::ModuleDecl(decl) = item else { continue };
            match decl {
                ModuleDecl::ExportDecl(export) => {
                    for (name, value, ty) in self.declared_names(&export.decl) {
                        self.modules[index].exports.insert(name, Export::Local { value, ty });
                    }
                }
                ModuleDecl::ExportDefaultExpr(_) | ModuleDecl::ExportDefaultDecl(_) => {
                    let export = match decl {
                        ModuleDecl::ExportDefaultDecl(d) => self.default_export(&d.decl),
                        _ => Export::Local { value: Some(self.default_symbol()), ty: None },
                    };
                    self.modules[index].exports.insert("default".to_owned(), export);
                    let declared = match decl {
                        ModuleDecl::ExportDefaultDecl(d) => declared_default(&d.decl),
                        _ => None,
                    };
                    let names = &mut self.modules[index].local_names;
                    names.extend(declared.map(|name| ("default".to_owned(), name.to_owned())));
                }
                // `export =` is the module's default to an `import x from` (esModuleInterop).
                ModuleDecl::TsExportAssignment(_) => {
                    self.modules[index].export_assignment = true;
                    let export = Export::Local { value: Some(self.default_symbol()), ty: None };
                    self.modules[index].exports.insert("default".to_owned(), export);
                }
                ModuleDecl::ExportNamed(named) => self.collect_named(index, named),
                ModuleDecl::ExportAll(all) => {
                    let source = all.src.value.to_string_lossy().into_owned();
                    if let Some(module) = resolve_specifier(&module_names, &from, &source) {
                        if all.type_only {
                            self.modules[index].type_star.push(module);
                        } else {
                            self.modules[index].star.push(module);
                        }
                        if !self.modules[index].imports.contains(&module) {
                            self.modules[index].imports.push(module);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Records the names of `export { … }` and `export { … } from`, as module `index` exports them.
    fn collect_named(&mut self, index: usize, named: &rtc_swc::ast::NamedExport) {
        let module_names: Vec<String> = self.modules.iter().map(|m| m.name.clone()).collect();
        let from = module_names[index].clone();
        let source = named.src.as_ref().map(|s| s.value.to_string_lossy().into_owned());
        let target = source.as_deref().and_then(|s| resolve_specifier(&module_names, &from, s));
        for listed in &named.specifiers {
            if let (ExportSpecifier::Namespace(namespace), Some(module)) = (listed, target) {
                self.collect_namespace_export(index, export_name(&namespace.name), module, named.type_only);
                continue;
            }
            let ExportSpecifier::Named(spec) = listed else { continue };
            let orig = export_name(&spec.orig);
            let exported = spec.exported.as_ref().map_or_else(|| orig.clone(), export_name);
            let export = match (&source, target) {
                (Some(_), Some(module)) => {
                    if !self.modules[index].imports.contains(&module) {
                        self.modules[index].imports.push(module);
                    }
                    Export::From { module, name: orig, type_only: named.type_only || spec.is_type_only }
                }
                (Some(_), None) => Export::Local { value: None, ty: Some(well_known::ERROR) },
                (None, _) => {
                    // `export type { A }` exports the type only: an importer cannot read it as a value.
                    let type_only = named.type_only || spec.is_type_only;
                    let value = self.lookup(&orig).filter(|_| !type_only);
                    if type_only && self.lookup(&orig).is_some() {
                        self.declared.type_only_names.insert((index, exported.clone()));
                    }
                    let ty = self.lookup_type_name(&orig);
                    if let Some(namespace) = self.lookup_namespace(&orig)
                        && !self.declared.namespace_modules.contains_key(&namespace)
                    {
                        self.modules[index].namespaces.insert(exported.clone(), namespace);
                    }
                    self.modules[index].local_names.insert(exported.clone(), orig);
                    Export::Local { value, ty }
                }
            };
            self.modules[index].exports.insert(exported, export);
        }
    }

    /// `export * as name from "m"`: `name` is a value, the object of `m`'s exported values, beside a type of the
    /// same name the module may export.
    fn collect_namespace_export(&mut self, index: usize, name: String, module: usize, type_only: bool) {
        let symbol = self.default_symbol();
        self.declared.namespace_exports.insert(symbol, module);
        if type_only {
            self.declared.type_only_exports.insert(symbol);
        }
        let ty = match self.modules[index].exports.get(&name) {
            Some(Export::Local { ty, .. }) => *ty,
            _ => None,
        };
        self.modules[index].exports.insert(name, Export::Local { value: Some(symbol), ty });
    }

    /// A module with more than one default value: when each is a function with a body, TS2323 and TS2393 at each
    /// one's name; otherwise TS2528 at each. An interface may share the default with a value.
    fn check_default_exports(&mut self, module: &Module) {
        let defaults: Vec<(Span, bool)> = module
            .body
            .iter()
            .filter_map(|item| match item {
                ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => Some((export.span, false)),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
                    DefaultDecl::Fn(f) if f.function.body.is_some() => {
                        Some((f.ident.as_ref().map_or(export.span, |i| i.span), true))
                    }
                    DefaultDecl::Class(c) => Some((c.ident.as_ref().map_or(export.span, |i| i.span), false)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        if defaults.len() < 2 {
            return;
        }
        let functions = defaults.iter().all(|(_, function)| *function);
        for (span, _) in defaults {
            if functions {
                self.report(codes::DUPLICATE, span, "Cannot redeclare exported variable 'default'.".to_owned());
                self.report(codes::DUPLICATE, span, "Duplicate function implementation.".to_owned());
            } else {
                self.report(codes::DUPLICATE, span, "A module cannot have multiple default exports.".to_owned());
            }
        }
    }

    /// What an `export default` declaration exports: an interface's type, or the value a class or a function binds,
    /// with a symbol of its own when it has no name.
    fn default_export(&mut self, decl: &DefaultDecl) -> Export {
        let named = match decl {
            DefaultDecl::TsInterfaceDecl(i) => {
                return Export::Local { value: None, ty: self.lookup_type_name(&i.id.sym) };
            }
            // A class is a value and the type of its instances.
            DefaultDecl::Class(c) => {
                let value = c.ident.as_ref().and_then(|i| self.lookup(&i.sym));
                let ty = self.lookup_type_name(crate::check_decl::default_class_name(c).1);
                return Export::Local { value: Some(value.unwrap_or_else(|| self.default_symbol())), ty };
            }
            DefaultDecl::Fn(f) => f.ident.as_ref().and_then(|i| self.lookup(&i.sym)),
        };
        Export::Local { value: Some(named.unwrap_or_else(|| self.default_symbol())), ty: None }
    }

    /// A symbol for the default export of an expression, whose type the error type stands for until it is checked.
    fn default_symbol(&mut self) -> usize {
        let index =
            self.declare(crate::binder::UNNAMED, well_known::ERROR, SymbolKind::Const, rtc_swc::common::DUMMY_SP);
        self.symbols[index].reached = true;
        self.mark_assigned(index);
        index
    }

    /// The names a declaration binds: each with its value symbol and its type.
    fn declared_names(&self, decl: &Decl) -> Vec<(String, Option<usize>, Option<TypeId>)> {
        let mut out = Vec::new();
        match decl {
            Decl::Fn(f) => out.push((f.ident.sym.to_string(), self.lookup(&f.ident.sym), None)),
            // A class is a value and the type of its instances; `export type` passes on the type alone.
            Decl::Class(c) => {
                out.push((c.ident.sym.to_string(), self.lookup(&c.ident.sym), self.lookup_type_name(&c.ident.sym)));
            }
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
            Decl::TsEnum(e) => {
                out.push((e.id.sym.to_string(), self.lookup(&e.id.sym), self.lookup_type_name(&e.id.sym)));
            }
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
            Some(Export::Local { value: Some(v), ty }) if self.declared.type_only_exports.contains(v) => {
                Some(Resolved { value: None, ty: *ty, type_only_value: true })
            }
            Some(Export::Local { value, ty }) => {
                let type_only_value = self.declared.type_only_names.contains(&(module, name.to_owned()));
                Some(Resolved { value: *value, ty: *ty, type_only_value })
            }
            Some(Export::From { module, name, type_only }) => {
                let found = self.exported(*module, name, depth + 1)?;
                Some(if *type_only { as_type_only(found) } else { found })
            }
            None if name == "default" => None,
            None => self.modules[module].star.iter().find_map(|m| self.exported(*m, name, depth + 1)).or_else(|| {
                let types = &self.modules[module].type_star;
                types.iter().find_map(|m| self.exported(*m, name, depth + 1)).map(as_type_only)
            }),
        }
    }

    /// The names module `module` exports, sorted, those of the modules it re-exports with `export *` included.
    fn exported_names(&self, module: usize) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let mut seen = vec![module];
        let mut next = 0;
        while let Some(current) = seen.get(next).copied() {
            let own = self.modules[current].exports.keys();
            // `export *` leaves out the default export.
            names.extend(own.filter(|n| current == module || *n != "default").cloned());
            for star in &self.modules[current].star {
                if !seen.contains(star) {
                    seen.push(*star);
                }
            }
            next += 1;
        }
        names.sort();
        names.dedup();
        names
    }

    /// The types module `module` exports, by name, its re-exports included.
    fn exported_types(&self, module: usize) -> HashMap<String, TypeId> {
        self.exported_names(module)
            .into_iter()
            .filter_map(|name| {
                let ty = self.exported(module, &name, 0)?.ty?;
                Some((name, ty))
            })
            .collect()
    }

    /// The exported names of module `module`, each with the type of its value, or the type it names.
    pub(crate) fn export_types(&self, module: usize) -> Vec<(String, TypeId)> {
        self.exported_names(module)
            .into_iter()
            .filter_map(|name| {
                let found = self.exported(module, &name, 0)?;
                let ty = found.value.map(|v| self.symbols[v].ty).or(found.ty)?;
                Some((name, ty))
            })
            .collect()
    }

    /// The value symbols of the names of [`Self::export_types`], in the same order.
    pub(crate) fn export_symbols(&self, module: usize) -> Vec<(String, usize)> {
        let value = |name: String| self.exported(module, &name, 0)?.value.map(|v| (name, v));
        self.export_types(module).into_iter().filter_map(|(name, _)| value(name)).collect()
    }

    /// Binds, before the module is hoisted, the imports of modules already hoisted or not in the program.
    pub(crate) fn bind_early_imports(&mut self, module: &Module, hoisted: &[bool]) {
        let names: Vec<String> = self.modules.iter().map(|m| m.name.clone()).collect();
        for import in module.body.iter().filter_map(as_import) {
            let specifier = import.src.value.to_string_lossy().into_owned();
            let target = resolve_specifier(&names, &names[self.file], &specifier);
            // `import * as name` makes an object of the exported values, whose types are known once their module is
            // checked: it is bound then.
            let namespace = import.specifiers.iter().any(|s| matches!(s, ImportSpecifier::Namespace(_)));
            if !namespace && target.is_none_or(|t| hoisted[t]) {
                self.bind_import(import);
                self.early_imports.insert((self.file, import.span));
            }
            // Its name is declared now, so `export { ns }` exports it; its type comes when it is bound.
            for specifier in &import.specifiers {
                if let ImportSpecifier::Namespace(namespace) = specifier {
                    let kind = if import.type_only { SymbolKind::TypeImport } else { SymbolKind::Const };
                    self.bind_imported(
                        &namespace.local,
                        Some(Resolved { value: None, ty: None, type_only_value: false }),
                        kind,
                    );
                    // The types of a module already hoisted are read through it by the declarations of this one.
                    if let Some(module) = target.filter(|t| hoisted[*t]) {
                        self.declare_module_object(&namespace.local.sym, module);
                    }
                }
            }
        }
    }

    /// The module of the program a specifier written in the module being checked names; TS2307 when there is none.
    pub(crate) fn resolve_source(&mut self, src: &rtc_swc::ast::Str) -> Option<usize> {
        self.resolve_module(src, false)
    }

    /// The module a specifier names; TS2307 when there is none, or TS2882 for an import of its side effects only
    /// (`import "m"`).
    fn resolve_module(&mut self, src: &rtc_swc::ast::Str, side_effect: bool) -> Option<usize> {
        let module_names: Vec<String> = self.modules.iter().map(|m| m.name.clone()).collect();
        let module_name = src.value.to_string_lossy().into_owned();
        let target = resolve_specifier(&module_names, &module_names[self.file], &module_name);
        if target.is_none() && side_effect {
            let message = format!("Cannot find module or type declarations for side-effect import of '{module_name}'.");
            self.report_official(2882, src.span, message);
        } else if target.is_none() {
            let message = format!("Cannot find module '{module_name}' or its corresponding type declarations.");
            self.report_official(2307, src.span, message);
        }
        target
    }

    /// Binds the names an import declaration brings into the module being checked: TS2307 for a module that is not
    /// in the program, TS2305 for a name it does not export.
    pub fn bind_import(&mut self, import: &ImportDecl) {
        let module_name = import.src.value.to_string_lossy().into_owned();
        self.check_type_only_attributes(import.type_only, import.with.as_deref(), import.src.span);
        let target = self.resolve_module(&import.src, import.specifiers.is_empty());
        if let Some(module) = target {
            let file = self.file;
            if !self.modules[file].imports.contains(&module) {
                self.modules[file].imports.push(module);
            }
        }
        for specifier_node in &import.specifiers {
            match specifier_node {
                ImportSpecifier::Named(named) => {
                    self.bind_named_import(named, target, &module_name, import.type_only || named.is_type_only);
                }
                ImportSpecifier::Default(default) => {
                    let found = target.map(|m| self.exported(m, "default", 0));
                    if let Some(None) = found {
                        let message = format!("Module '\"{module_name}\"' has no default export.");
                        self.report_official(1192, default.local.span, message);
                    }
                    let kind = if import.type_only { SymbolKind::TypeImport } else { SymbolKind::Const };
                    self.bind_imported(&default.local, found.flatten(), kind);
                    if let Some(generic) = target.and_then(|m| self.exported_generic(m, "default")) {
                        self.declare_imported_generic(&default.local.sym, generic);
                    }
                }
                ImportSpecifier::Namespace(namespace) => {
                    let kind = if import.type_only { SymbolKind::TypeImport } else { SymbolKind::Const };
                    self.bind_namespace_import(&namespace.local, target, kind);
                }
            }
        }
    }

    /// Binds a name `import { … }` lists: TS2305 for one the module does not export.
    fn bind_named_import(
        &mut self,
        named: &rtc_swc::ast::ImportNamedSpecifier,
        target: Option<usize>,
        module_name: &str,
        type_only: bool,
    ) {
        let imported = named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), export_name);
        let found = target.map(|m| self.exported(m, &imported, 0));
        let namespace = target.and_then(|m| self.modules[m].namespaces.get(&imported).copied());
        if let Some(index) = namespace {
            self.declare_namespace(&named.local.sym, index);
            if type_only {
                let found = Resolved { value: None, ty: None, type_only_value: false };
                self.bind_imported(&named.local, Some(found), SymbolKind::TypeImport);
            }
            return;
        }
        if let Some(None) = found
            && !self.is_circular_alias(named.span.lo)
        {
            let has_default = target.is_some_and(|m| self.exported(m, "default", 0).is_some());
            let (official, message) = missing_export(module_name, &imported, has_default);
            let at = named.imported.as_ref().map_or(named.local.span, Spanned::span);
            self.report_official(official, at, message);
        }
        let kind = if type_only { SymbolKind::TypeImport } else { SymbolKind::Const };
        self.bind_imported(&named.local, found.flatten(), kind);
        self.place_import(named.span);
        if let Some(generic) = target.and_then(|m| self.exported_generic(m, &imported)) {
            self.declare_imported_generic(&named.local.sym, generic);
        }
    }

    /// `import * as ns`: `ns` is a value, the object of the module's exported values, and the module's exported
    /// types are read through it as through a namespace (`ns.Shape`).
    pub(crate) fn bind_namespace_import(
        &mut self,
        local: &rtc_swc::ast::Ident,
        target: Option<usize>,
        kind: SymbolKind,
    ) {
        let ty = target.map_or(well_known::ERROR, |m| self.namespace_type(m));
        let declared = self.lookup_local(&local.sym).is_some_and(|s| self.is_imported_symbol(s));
        if !declared {
            self.bind_imported(local, Some(Resolved { value: None, ty: None, type_only_value: false }), kind);
        }
        if let Some(index) = self.lookup_local(&local.sym) {
            self.symbols[index].ty = ty;
        }
        if let Some(module) = target {
            self.declare_module_object(&local.sym, module);
        }
    }

    /// Makes `name`, which holds the object of `module`, the namespace of the types the module exports.
    fn declare_module_object(&mut self, name: &str, module: usize) {
        if let Some(symbol) = self.lookup_local(name) {
            self.declared.namespace_exports.insert(symbol, module);
        }
        let types = self.exported_types(module);
        let index = self.namespaces.len();
        self.namespaces.push(types);
        self.declared.namespace_modules.insert(index, module);
        self.declare_namespace(name, index);
    }

    fn bind_imported(&mut self, local: &rtc_swc::ast::Ident, found: Option<Resolved>, kind: SymbolKind) {
        let found = found.unwrap_or(Resolved { value: None, ty: Some(well_known::ERROR), type_only_value: false });
        // An export that is only a type binds no value: a local value of the same name merges with it. One that
        // could not be resolved binds both, so its reads report nothing more; `import type` binds a name whose
        // reads as a value are TS1361.
        let unresolved = found.ty.is_none_or(|ty| ty == well_known::ERROR) && found.value.is_none();
        let binds_value =
            found.value.is_some() || unresolved || kind == SymbolKind::TypeImport || found.type_only_value;
        // A value an `export type` left out is bound so that reading it reports TS1362.
        let kind = if found.type_only_value && found.value.is_none() && kind == SymbolKind::Const {
            SymbolKind::TypeExport
        } else {
            kind
        };
        // An import bound after the module's own declarations (`import * as ns`) leaves a local of its name in place.
        let local_first = self.lookup_local(&local.sym).is_some_and(|s| !self.is_imported_symbol(s));
        // `import type` of an interface or an alias binds a type alone: reading it as a value is TS2693, not TS1361.
        let type_alone = found.value.is_none() && !found.type_only_value && !unresolved;
        let symbol = (binds_value && !local_first && !type_alone).then(|| {
            // `export * as ns from` exports the object of the module it names.
            let ty = match found.value {
                Some(v) => match self.declared.namespace_exports.get(&v).copied() {
                    Some(module) => self.namespace_type(module),
                    None => self.symbols[v].ty,
                },
                None => well_known::ERROR,
            };
            let index = self.declare(&local.sym, ty, kind, local.span);
            self.symbols[index].reached = true;
            self.mark_assigned(index);
            self.symbols[index].alias = found.value;
            index
        });
        if let Some(ty) = found.ty {
            self.declare_type(&local.sym, ty);
        }
        // A name for the object of a module (`export * as ns from`) reads that module's types too.
        if let Some(module) = found.value.and_then(|v| self.declared.namespace_exports.get(&v).copied()) {
            self.declare_module_object(&local.sym, module);
        }
        let has_type = found.ty.is_some_and(|ty| ty != well_known::ERROR);
        self.record_import(local, symbol, binds_value, has_type);
    }

    /// The type of `import * as ns`: an object of the module's exported values.
    pub(crate) fn namespace_type(&mut self, module: usize) -> TypeId {
        self.namespace_type_in(module, &mut Vec::new())
    }

    /// The type of the object of `module` inside those of `outer`, whose own object a cycle of `export * as` reads
    /// as the error type.
    fn namespace_type_in(&mut self, module: usize, outer: &mut Vec<usize>) -> TypeId {
        if outer.contains(&module) {
            return well_known::ERROR;
        }
        outer.push(module);
        let mut properties = Vec::new();
        for name in self.exported_names(module) {
            let Some(value) = self.exported(module, &name, 0).and_then(|found| found.value) else { continue };
            // A name the module knows as a type alone (`import type`) is no member of its object.
            if matches!(self.symbols[value].kind, SymbolKind::TypeImport | SymbolKind::TypeExport) {
                continue;
            }
            let ty = match self.declared.namespace_exports.get(&value).copied() {
                Some(inner) => self.namespace_type_in(inner, outer),
                None => self.symbols[value].ty,
            };
            properties.push(Property { readonly: true, ..Property::new(name, ty) });
        }
        outer.pop();
        self.types.intern(Type::Object { properties, calls: Vec::new() })
    }

    /// Opens the scope of module `index` for checking: the one its hoisting filled.
    pub fn enter_module(&mut self, index: usize) {
        self.file = index;
        self.ambient = self.modules[index].name.ends_with(".d.ts");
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

/// The name of the type a default export declares.
fn declared_default(decl: &DefaultDecl) -> Option<&str> {
    match decl {
        DefaultDecl::Class(class) => Some(crate::check_decl::default_class_name(class).1),
        DefaultDecl::TsInterfaceDecl(interface) => Some(&interface.id.sym),
        DefaultDecl::Fn(_) => None,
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

/// TS2305 for a name a module does not export; TS2614 when the module has a default export, which the message
/// suggests importing instead.
pub(crate) fn missing_export(module_name: &str, imported: &str, has_default: bool) -> (u32, String) {
    if has_default {
        let message = format!(
            "Module '\"{module_name}\"' has no exported member '{imported}'. Did you mean to use 'import {imported} from \"{module_name}\"' instead?"
        );
        (2614, message)
    } else {
        (2305, format!("Module '\"{module_name}\"' has no exported member '{imported}'."))
    }
}

/// The order to hoist modules in: each after the modules it imports, a cycle in the order of the files.
pub(crate) fn hoisting_order(infos: &[ModuleInfo], modules: &[Option<Module>]) -> Vec<usize> {
    let names: Vec<String> = infos.iter().map(|m| m.name.clone()).collect();
    let deps: Vec<Vec<usize>> = modules
        .iter()
        .enumerate()
        .map(|(i, module)| {
            module
                .iter()
                .flat_map(|m| &m.body)
                .filter_map(|item| sources(item))
                .filter_map(|s| resolve_specifier(&names, &names[i], s))
                .chain(module.iter().flat_map(|m| crate::import_types::imported_by_types(m, &names, &names[i])))
                .collect()
        })
        .collect();
    let mut order = Vec::new();
    let mut state = vec![0_u8; modules.len()];
    for start in 0..modules.len() {
        visit(start, &deps, &mut state, &mut order);
    }
    order
}

/// Adds `module` to `order` after its dependencies; a module met again on the path closes a cycle.
fn visit(module: usize, deps: &[Vec<usize>], state: &mut [u8], order: &mut Vec<usize>) {
    if state[module] != 0 {
        return;
    }
    state[module] = 1;
    for dep in &deps[module] {
        visit(*dep, deps, state, order);
    }
    state[module] = 2;
    order.push(module);
}

/// The module an import or a re-export names.
fn sources(item: &ModuleItem) -> Option<&str> {
    let ModuleItem::ModuleDecl(decl) = item else { return None };
    let source = match decl {
        ModuleDecl::Import(import) => &import.src,
        ModuleDecl::ExportNamed(named) => named.src.as_ref()?,
        ModuleDecl::ExportAll(all) => &all.src,
        _ => return None,
    };
    source.value.as_str()
}
