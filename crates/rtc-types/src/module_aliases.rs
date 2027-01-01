//! Aliases between modules and names: an import or an export list whose names come back to themselves
//! (TS2303), `import A = B.C` over an enum or a namespace (TS2503, TS2694, TS2702, TS1392) with its conflicts
//! (TS2440, TS2395), and `export *` from a module that exports with `export =` (TS2498).

use std::collections::HashMap;

use rtc_swc::ast::{
    ExportSpecifier, ImportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem, Str, TsEntityName,
    TsImportEqualsDecl, TsModuleRef,
};
use rtc_swc::common::{BytePos, Span};

use crate::binder::{Checker, SymbolKind};
use crate::intern::{Type, TypeId, well_known};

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

    /// Whether following `alias` comes back to it.
    fn circular(&self, alias: &AliasName) -> bool {
        let mut current = alias;
        for _ in 0..=self.targets.len() {
            match self.targets.get(current) {
                Some(next) if next == alias => return true,
                Some(next) => current = next,
                None => return false,
            }
        }
        false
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
                _ => {}
            }
        }
    }
}

impl Checker {
    /// TS2303 at each import and each listed export whose name comes back to itself through the program's modules.
    pub(crate) fn check_alias_cycles(&mut self, modules: &[Option<Module>], is_checked: impl Fn(usize) -> bool) {
        let mut aliases = Aliases::default();
        for (index, ast) in modules.iter().enumerate().filter(|(index, _)| is_checked(*index)) {
            let Some(ast) = ast else { continue };
            aliases.collect(index, ast, |src| self.links.target(index, &src.value.to_string_lossy()));
        }
        let file = self.file;
        for (alias, at) in &aliases.written {
            if aliases.circular(alias) {
                self.file = alias.module;
                let message = format!("Circular definition of import alias '{}'.", alias.name);
                self.report_official(2303, *at, message);
                self.declared.circular_aliases.insert((alias.module, at.lo));
            }
        }
        self.check_alias_types(modules, &aliases, is_checked);
        self.file = file;
    }

    /// TS2456 at each type alias made of itself through the aliases of other modules.
    fn check_alias_types(&mut self, modules: &[Option<Module>], aliases: &Aliases, is_checked: impl Fn(usize) -> bool) {
        let mut parts: HashMap<AliasName, (Span, Vec<AliasName>)> = HashMap::new();
        for (module, ast) in modules.iter().enumerate().filter(|(module, _)| is_checked(*module)) {
            for alias in ast.iter().flat_map(|ast| &ast.body).filter_map(type_alias) {
                let mut names = Vec::new();
                crate::circular::made_of(&alias.type_ann, &mut names);
                let local = |name: &str| AliasName { module, name: name.to_owned(), exported: false };
                let made_of = names.into_iter().map(local).collect();
                parts.insert(local(&alias.id.sym), (alias.id.span, made_of));
            }
        }
        // A name an import binds, or a module exports, is the declaration at the end of its aliases.
        let declaration = |name: &AliasName| {
            let mut current = name.clone();
            for _ in 0..=aliases.targets.len() {
                let own = AliasName { exported: false, ..current.clone() };
                // An import of the name comes first: the two conflict (TS2440).
                if parts.contains_key(&own) && !aliases.targets.contains_key(&own) {
                    return Some(own);
                }
                current = aliases.targets.get(&current)?.clone();
            }
            None
        };
        let circular = |start: &AliasName| {
            let mut seen: Vec<AliasName> = Vec::new();
            let mut pending = vec![start.clone()];
            while let Some((_, made_of)) = pending.pop().and_then(|name| parts.get(&name)) {
                for part in made_of.iter().filter_map(declaration) {
                    if part == *start {
                        return true;
                    }
                    if !seen.contains(&part) {
                        seen.push(part.clone());
                        pending.push(part);
                    }
                }
            }
            false
        };
        let found: Vec<(AliasName, Span)> =
            parts.iter().filter(|(name, _)| circular(name)).map(|(name, (at, _))| (name.clone(), *at)).collect();
        for (alias, at) in found {
            self.file = alias.module;
            let message = format!("Type alias '{}' circularly references itself.", alias.name);
            self.report_numbered(crate::codes::CIRCULAR, 2456, at, message);
        }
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

    /// Binds each `import A = ns.B` whose path goes through the object of a module already hoisted, for the
    /// declarations of this module to read.
    pub(crate) fn bind_early_aliases(&mut self, module: &Module) {
        for alias in module.body.iter().filter_map(entity_alias) {
            let TsModuleRef::TsEntityName(target) = &alias.module_ref else { continue };
            self.bind_module_alias(alias, target);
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
                // A path through a module is bound with the module's imports.
                let TsEntityName::Ident(root) = &qualified.left else {
                    return (well_known::ERROR, Some(well_known::ERROR));
                };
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
            self.bind_module_alias(alias, target);
            self.check_type_only_path(alias, target);
            let exports = listed_exports(module, &alias.id.sym);
            if self.check_alias_target(target, alias.is_export || !exports.is_empty()) && !exports.is_empty() {
                self.report_unresolved_alias(alias, &exports);
            }
            self.check_alias_conflict(alias, module);
        }
    }

    /// The module whose object a path names: `import * as ns`, and a name it exports that is one (`ns.inner`).
    pub(crate) fn module_named(&self, path: &TsEntityName) -> Option<usize> {
        match path {
            TsEntityName::Ident(name) => {
                let namespace = self.lookup_namespace(&name.sym)?;
                self.declared.namespace_modules.get(&namespace).copied()
            }
            TsEntityName::TsQualifiedName(qualified) => {
                let outer = self.module_named(&qualified.left)?;
                let value = self.exported(outer, &qualified.right.sym, 0)?.value?;
                self.declared.namespace_exports.get(&value).copied()
            }
        }
    }

    /// The namespace a path names that a module declares: one of this module, or one another module exports.
    fn namespace_named(&self, path: &TsEntityName) -> Option<usize> {
        match path {
            TsEntityName::Ident(name) => self.lookup_namespace(&name.sym),
            TsEntityName::TsQualifiedName(qualified) => {
                let outer = self.module_named(&qualified.left)?;
                self.modules[outer].namespaces.get(&*qualified.right.sym).copied()
            }
        }
    }

    /// Gives `import A = ns.B` the value and the type `B` has in its module, once the imports of this one are bound:
    /// hoisting declared it without them.
    fn bind_module_alias(&mut self, alias: &TsImportEqualsDecl, target: &TsEntityName) {
        if let Some(module) = self.module_named(target) {
            self.undeclare_type(&alias.id.sym);
            self.bind_namespace_import(&alias.id, Some(module), SymbolKind::Const);
            return;
        }
        if let Some(index) = self.namespace_named(target) {
            self.undeclare_type(&alias.id.sym);
            self.declare_namespace(&alias.id.sym, index);
            return;
        }
        let TsEntityName::TsQualifiedName(qualified) = target else { return };
        if self.module_named(&qualified.left).is_none()
            && let Some(index) = self.namespace_named(&qualified.left)
        {
            // The values of a declared namespace are not modelled: only its types are known.
            let named = self.namespaces[index].get(&*qualified.right.sym).cloned().unwrap_or_default();
            if let Some(ty) = named.ty {
                self.declare_type(&alias.id.sym, ty);
            }
            if let Some(generic) = named.generic {
                self.declare_imported_generic(&alias.id.sym, generic);
            }
            return;
        }
        let Some(module) = self.module_named(&qualified.left) else { return };
        let Some(found) = self.exported(module, &qualified.right.sym, 0) else { return };
        if let (Some(value), Some(local)) = (found.value, self.lookup_local(&alias.id.sym)) {
            self.symbols[local].ty = self.symbols[value].ty;
        }
        let Some(ty) = found.ty else {
            self.undeclare_type(&alias.id.sym);
            return;
        };
        self.declare_type(&alias.id.sym, ty);
        if let Some(generic) = self.exported_generic(module, &qualified.right.sym) {
            self.declare_imported_generic(&alias.id.sym, generic);
        }
    }

    /// Reports an alias of what only a type is known of, any name of its path included: TS1380 for a name `import
    /// type` brought, here or in the module it is read from, and TS1379 for one `export type` passed on.
    fn check_type_only_path(&mut self, alias: &TsImportEqualsDecl, target: &TsEntityName) {
        let mut path = target;
        while let TsEntityName::TsQualifiedName(qualified) = path {
            if let Some(module) = self.module_named(&qualified.left)
                && let Some(found) = self.exported(module, &qualified.right.sym, 0)
            {
                self.check_type_only_name(found.value, found.type_only_value, target);
                // The alias names the type alone: reading it as a value is TS1362.
                if let Some(symbol) = self.lookup_local(&alias.id.sym).filter(|_| found.type_only_value) {
                    self.symbols[symbol].kind = SymbolKind::TypeExport;
                }
            }
            path = &qualified.left;
        }
        if let TsEntityName::Ident(root) = path {
            self.check_type_only_name(self.lookup(&root.sym), false, target);
        }
    }

    /// Reports at `target` one name of its path, whose value is `value`.
    fn check_type_only_name(&mut self, value: Option<usize>, exported_as_type: bool, target: &TsEntityName) {
        let imported = value.is_some_and(|value| self.symbols[value].kind == SymbolKind::TypeImport);
        let (official, how) = match (exported_as_type, imported) {
            (true, _) => (1379, "exported using 'export type'"),
            (false, true) => (1380, "imported using 'import type'"),
            (false, false) => return,
        };
        let message = format!("An import alias cannot reference a declaration that was {how}.");
        self.report_official(official, rtc_swc::common::Spanned::span(target), message);
    }

    /// The first name must be an enum or a namespace, and an enum must have the member after it.
    /// Whether nothing declares it.
    fn check_alias_target(&mut self, target: &TsEntityName, exported: bool) -> bool {
        let mut path = target;
        let mut member = None;
        while let TsEntityName::TsQualifiedName(qualified) = path {
            member = Some(&qualified.right);
            path = &qualified.left;
        }
        let TsEntityName::Ident(root) = path else { return false };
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
        } else if &**name != "globalThis"
            && self.lookup_namespace(name).is_none()
            && self.modelled_namespace(name).is_none()
        {
            if declared.is_some() {
                let message = format!("'{name}' only refers to a type, but is being used as a namespace here.");
                self.report_official(2702, root.span, message);
                return false;
            }
            if exported && self.lookup(name).is_none() {
                self.unbound_name(root);
            }
            self.report_official(2503, root.span, format!("Cannot find namespace '{name}'."));
            return true;
        }
        false
    }

    /// TS2303 at an alias of a name nothing declares and at its `exports`, the places where a list exports it: the
    /// official compiler looks for it in itself.
    fn report_unresolved_alias(&mut self, alias: &TsImportEqualsDecl, exports: &[Span]) {
        for at in std::iter::once(&alias.span).chain(exports) {
            self.report_official(2303, *at, format!("Circular definition of import alias '{}'.", alias.id.sym));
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
                ModuleItem::Stmt(rtc_swc::ast::Stmt::Decl(decl)) => (decl, false),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => (&export.decl, true),
                _ => continue,
            };
            let mut names = Vec::new();
            if let rtc_swc::ast::Decl::Var(var) = decl {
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

/// The type alias an item declares, if it is one.
fn type_alias(item: &ModuleItem) -> Option<&rtc_swc::ast::TsTypeAliasDecl> {
    use rtc_swc::ast::{Decl, Stmt};
    match item {
        ModuleItem::Stmt(Stmt::Decl(Decl::TsTypeAlias(alias))) => Some(alias),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
            Decl::TsTypeAlias(alias) => Some(alias),
            _ => None,
        },
        _ => None,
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

/// Where the lists of a module export its own `name`.
fn listed_exports(module: &Module, name: &str) -> Vec<Span> {
    let lists = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(list)) if list.src.is_none() => Some(list),
        _ => None,
    });
    let named = lists.flat_map(|list| &list.specifiers).filter_map(|specifier| match specifier {
        ExportSpecifier::Named(named) if text(&named.orig) == name => Some(named.span),
        _ => None,
    });
    named.collect()
}
