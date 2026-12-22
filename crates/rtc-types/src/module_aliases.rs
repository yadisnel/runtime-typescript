//! Aliases between modules and names (007 FR-001): an import or an export list whose names come back to themselves
//! (TS2303), or the type aliases of several modules that do (TS2456), `import A = B.C` over an enum or a namespace
//! (TS2503, TS2694, TS2702, TS1392) or a name that is a type only (TS1379, TS1380) with its conflicts (TS2440,
//! TS2395), and `export *` from a module that exports with `export =` (TS2498).

use std::collections::HashMap;

use rtc_swc::ast::{
    Decl, ExportSpecifier, ImportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem, Stmt, Str, TsEntityName,
    TsImportEqualsDecl, TsModuleRef, TsType, TsTypeAliasDecl,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::{Checker, SymbolKind};
use crate::intern::{Type, TypeId, well_known};
use crate::modules::resolve_specifier;

/// A name of a module: one it binds by importing it, or one it exports.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct AliasName {
    module: usize,
    name: String,
    exported: bool,
}

/// What each alias of the program stands for, and where each is written with the name it gives.
#[derive(Default)]
struct Aliases {
    targets: HashMap<AliasName, AliasName>,
    written: Vec<(AliasName, Span)>,
    /// The type aliases that only name another type (`type A = B`), with where their names are.
    types: HashMap<AliasName, Span>,
}

/// The name a type is written as, when it is nothing else.
fn named_type(ty: &TsType) -> Option<&str> {
    match ty {
        TsType::TsParenthesizedType(paren) => named_type(&paren.type_ann),
        TsType::TsTypeRef(reference) => match &reference.type_name {
            TsEntityName::Ident(name) => Some(&name.sym),
            TsEntityName::TsQualifiedName(_) => None,
        },
        _ => None,
    }
}

fn text(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(ident) => ident.sym.to_string(),
        ModuleExportName::Str(s) => s.value.to_string_lossy().into_owned(),
    }
}

impl Aliases {
    fn add(&mut self, alias: AliasName, target: AliasName, at: Span) {
        self.written.push((alias.clone(), at));
        self.targets.insert(alias, target);
    }

    /// The names between `alias` and itself, when following it comes back to it.
    fn cycle<'a>(&'a self, alias: &'a AliasName) -> Option<Vec<&'a AliasName>> {
        let mut path = Vec::new();
        let mut current = alias;
        while path.len() <= self.targets.len() {
            current = self.targets.get(current)?;
            path.push(current);
            if current == alias {
                return Some(path);
            }
        }
        None
    }

    /// Records `type A = B`, exported or not.
    fn collect_type(&mut self, module: usize, alias: &TsTypeAliasDecl, exported: bool) {
        let own = |name: &str, exported| AliasName { module, name: name.to_owned(), exported };
        let name = own(&alias.id.sym, false);
        if exported {
            self.targets.insert(own(&alias.id.sym, true), name.clone());
        }
        // An alias of its own name is the module's own cycle.
        if let Some(target) = named_type(&alias.type_ann).filter(|_| !self.targets.contains_key(&name)) {
            self.targets.insert(name.clone(), own(target, false));
            self.types.insert(name, alias.id.span);
        }
    }

    /// Records the aliases of a module; `resolve` finds the module a specifier names.
    fn collect(&mut self, module: usize, ast: &Module, resolve: impl Fn(&Str) -> Option<usize>) {
        let own = |name: String, exported| AliasName { module, name, exported };
        for item in &ast.body {
            match item {
                ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => {
                    let Some(from) = resolve(&import.src) else { continue };
                    for specifier in &import.specifiers {
                        let ImportSpecifier::Named(named) = specifier else { continue };
                        let name = named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), text);
                        let target = AliasName { module: from, name, exported: true };
                        self.add(own(named.local.sym.to_string(), false), target, named.span);
                    }
                }
                ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(list)) => {
                    let from = list.src.as_deref().map(&resolve);
                    for specifier in &list.specifiers {
                        let ExportSpecifier::Named(named) = specifier else { continue };
                        let name = text(&named.orig);
                        let alias = own(named.exported.as_ref().map_or_else(|| name.clone(), text), true);
                        let target = match from {
                            Some(Some(from)) => AliasName { module: from, name, exported: true },
                            Some(None) => continue,
                            None => own(name, false),
                        };
                        self.add(alias, target, named.span);
                    }
                }
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => {
                    if let Decl::TsTypeAlias(alias) = &export.decl {
                        self.collect_type(module, alias, true);
                    }
                }
                ModuleItem::Stmt(Stmt::Decl(Decl::TsTypeAlias(alias))) => self.collect_type(module, alias, false),
                _ => {}
            }
        }
    }
}

impl Checker {
    /// TS2303 at each import and each listed export whose name comes back to itself through the program's modules, or
    /// TS2456 at the type aliases of such a cycle when it has any.
    pub(crate) fn check_alias_cycles(&mut self, modules: &[Option<Module>]) {
        let names: Vec<String> = self.modules.iter().map(|m| m.name.clone()).collect();
        let mut aliases = Aliases::default();
        for (index, ast) in modules.iter().enumerate() {
            let Some(ast) = ast else { continue };
            aliases.collect(index, ast, |src| resolve_specifier(&names, &names[index], &src.value.to_string_lossy()));
        }
        let file = self.file;
        for (alias, at) in &aliases.written {
            if aliases.cycle(alias).is_some_and(|cycle| !cycle.iter().any(|name| aliases.types.contains_key(name))) {
                self.file = alias.module;
                let message = format!("Circular definition of import alias '{}'.", alias.name);
                self.report_official(2303, *at, message);
                self.declared.circular_aliases.insert((alias.module, at.lo));
            }
        }
        for (alias, at) in &aliases.types {
            // A cycle inside one module is found with its declarations.
            if aliases.cycle(alias).is_some_and(|cycle| cycle.iter().any(|name| name.module != alias.module)) {
                self.file = alias.module;
                let message = format!("Type alias '{}' circularly references itself.", alias.name);
                self.report_numbered(crate::codes::CIRCULAR, 2456, *at, message);
            }
        }
        self.file = file;
    }

    /// Whether the import or the listed export written at `at` in the module being checked is part of a cycle.
    pub(crate) fn is_circular_alias(&self, at: BytePos) -> bool {
        self.declared.circular_aliases.contains(&(self.file, at))
    }

    /// TS2498 for `export *` from a module that exports with `export =`, at the module's name.
    pub(crate) fn check_star_source(&mut self, module: usize, src: &Str) {
        if self.modules[module].export_assignment {
            let name = src.value.to_string_lossy();
            let message = format!("Module '\"{name}\"' uses 'export =' and cannot be used with 'export *'.");
            self.report_official(2498, src.span, message);
        }
    }

    /// Binds `import A = B.C`, once the declarations of its module are.
    pub(crate) fn bind_import_aliases(&mut self, module: &Module) {
        for alias in module.body.iter().filter_map(entity_alias) {
            let TsModuleRef::TsEntityName(target) = &alias.module_ref else { continue };
            let (value, ty) = self.alias_target(target);
            if self.lookup_local(&alias.id.sym).is_none() {
                let index = self.declare(&alias.id.sym, value, SymbolKind::Const, alias.id.span);
                self.symbols[index].reached = true;
                self.mark_assigned(index);
            }
            if let Some(ty) = ty.filter(|_| !self.scope_types().contains_key(&*alias.id.sym)) {
                self.declare_type(&alias.id.sym, ty);
            }
        }
    }

    /// The value and the type `Enum` or `Enum.Member` names; the error type for what is not modelled.
    fn alias_target(&mut self, target: &TsEntityName) -> (TypeId, Option<TypeId>) {
        let read =
            |checker: &Self, name: &str| checker.lookup(name).map_or(well_known::ERROR, |s| checker.symbols[s].ty);
        match target {
            TsEntityName::Ident(name) => (read(self, &name.sym), self.lookup_type_name(&name.sym)),
            TsEntityName::TsQualifiedName(qualified) => {
                let TsEntityName::Ident(root) = &qualified.left else { return (well_known::ERROR, None) };
                let object = read(self, &root.sym);
                let member = self.own_property(object, &qualified.right.sym).unwrap_or(well_known::ERROR);
                (member, Some(member))
            }
        }
    }

    /// The errors of the `import A = B.C` declarations of a module.
    pub(crate) fn check_import_aliases(&mut self, module: &Module) {
        for alias in module.body.iter().filter_map(entity_alias) {
            let TsModuleRef::TsEntityName(target) = &alias.module_ref else { continue };
            if alias.is_type_only {
                let message = "An import alias cannot use 'import type'".to_owned();
                self.report_official(1392, alias.span, message);
            }
            self.check_type_only_target(alias, target);
            self.check_alias_target(target, alias.is_export);
            self.check_alias_conflict(alias, module);
        }
    }

    /// TS1380 for a path that passes through a name imported with `import type`, and TS1379 for one exported with
    /// `export type`.
    fn check_type_only_target(&mut self, alias: &TsImportEqualsDecl, target: &TsEntityName) {
        let Some(kind) = self.type_only_step(target).and_then(|(_, kind)| kind) else { return };
        let (code, how) = if kind == SymbolKind::TypeImport {
            (1380, "imported using 'import type'")
        } else {
            // The alias names the type alone: reading it as a value is TS1362.
            if let Some(symbol) = self.lookup_local(&alias.id.sym) {
                self.symbols[symbol].kind = SymbolKind::TypeExport;
            }
            (1379, "exported using 'export type'")
        };
        let message = format!("An import alias cannot reference a declaration that was {how}.");
        self.report_official(code, target.span(), message);
    }

    /// The value a path names, and the kind of the first name of it that is a type only.
    fn type_only_step(&self, path: &TsEntityName) -> Option<(Option<usize>, Option<SymbolKind>)> {
        let kind = |symbol: usize| {
            let kind = self.symbols[symbol].kind;
            matches!(kind, SymbolKind::TypeImport | SymbolKind::TypeExport).then_some(kind)
        };
        match path {
            TsEntityName::Ident(name) => self.lookup(&name.sym).map(|symbol| (Some(symbol), kind(symbol))),
            TsEntityName::TsQualifiedName(qualified) => {
                let (left, found) = self.type_only_step(&qualified.left)?;
                if found.is_some() {
                    return Some((left, found));
                }
                let module = *self.declared.namespace_exports.get(&left?)?;
                let member = self.exported(module, &qualified.right.sym, 0)?;
                match member.value {
                    Some(symbol) => Some((Some(symbol), kind(symbol))),
                    None => member.type_only_value.then_some((None, Some(SymbolKind::TypeExport))),
                }
            }
        }
    }

    /// The first name must be an enum or a namespace, and an enum must have the member after it.
    fn check_alias_target(&mut self, target: &TsEntityName, exported: bool) {
        let mut path = target;
        let mut member = None;
        while let TsEntityName::TsQualifiedName(qualified) = path {
            member = Some(&qualified.right);
            path = &qualified.left;
        }
        let TsEntityName::Ident(root) = path else { return };
        let name = &root.sym;
        let declared = self.lookup_type_name(name);
        let is_enum = declared.is_some_and(|ty| {
            self.types.members(ty).iter().all(|m| matches!(self.types.get(*m), Type::EnumMember { .. }))
        });
        if is_enum {
            let object = self.lookup(name).map_or(well_known::ERROR, |s| self.symbols[s].ty);
            if let Some(member) = member.filter(|m| self.own_property(object, &m.sym).is_none()) {
                let message = format!("Namespace '{name}' has no exported member '{}'.", member.sym);
                self.report_official(2694, member.span, message);
            }
        } else if self.lookup_namespace(name).is_none() && self.modelled_namespace(name).is_none() {
            if declared.is_some() {
                let message = format!("'{name}' only refers to a type, but is being used as a namespace here.");
                self.report_official(2702, root.span, message);
                return;
            }
            if exported && self.lookup(name).is_none() {
                self.unbound_name(root);
            }
            self.report_official(2503, root.span, format!("Cannot find namespace '{name}'."));
        }
    }

    /// A namespace the program declares (`strict::namespace`) or one of the library (`Intl`).
    fn modelled_namespace(&self, name: &str) -> Option<()> {
        let own = self.lookup(name).is_some_and(|s| self.symbols[s].kind == SymbolKind::Function);
        (own || crate::builtins::lib_value(name)).then_some(())
    }

    /// TS2440 at an alias whose name a declaration of the module has with the same meaning, and TS2395 at both names
    /// when only that declaration is exported.
    fn check_alias_conflict(&mut self, alias: &TsImportEqualsDecl, module: &Module) {
        let name = &alias.id.sym;
        if alias.is_export {
            return;
        }
        let mut exported = Vec::new();
        let mut found = false;
        for item in &module.body {
            let (decl, is_exported) = match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => (decl, false),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => (&export.decl, true),
                _ => continue,
            };
            let mut names = Vec::new();
            if let Decl::Var(var) = decl {
                var.decls.iter().for_each(|d| crate::patterns::pattern_names(&d.name, &mut names));
            }
            let hoisted = crate::check_decl::Hoisted::Decl(decl);
            names.extend(crate::merging::declared_type_name(&hoisted).map(|(name, _, span)| (name, span)));
            for (_, span) in names.into_iter().filter(|(n, _)| n == &**name) {
                found = true;
                exported.extend(is_exported.then_some(span));
            }
        }
        if !found {
            return;
        }
        let message = format!("Import declaration conflicts with local declaration of '{name}'.");
        self.report_official(2440, alias.span, message);
        if exported.is_empty() {
            return;
        }
        exported.push(alias.id.span);
        for span in exported {
            let message =
                format!("Individual declarations in merged declaration '{name}' must be all exported or all local.");
            self.report_official(2395, span, message);
        }
    }
}

/// The `import A = B.C` an item holds, if it is one.
fn entity_alias(item: &ModuleItem) -> Option<&TsImportEqualsDecl> {
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::TsImportEquals(alias))
            if matches!(alias.module_ref, TsModuleRef::TsEntityName(_)) =>
        {
            Some(alias)
        }
        _ => None,
    }
}
