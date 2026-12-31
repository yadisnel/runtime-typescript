//! Checking of declarations and statements: hoisting, variables with their annotations, functions with
//! their parameters and returns, and the control flow of definite assignment.

use rtc_swc::ast::{
    Decl, DefaultDecl, ExportSpecifier, ForHead, Function, Module, ModuleDecl, ModuleExportName, ModuleItem, Pat, Stmt,
    TsTypeAnn, VarDecl, VarDeclKind,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{BodyRuns, Checker, ResultLiterals, ReturnContext, SymbolKind};
use crate::codes;
use crate::intern::{Parameter, Signature, Type, TypeId, well_known};
use crate::patterns::Binding;
use crate::thenables::Awaiting;

/// The name of a default export without one of its own.
const DEFAULT_NAME: &str = "default";

/// The length of the `return` keyword, where the official compiler reports a returned value that does not fit.
const RETURN_KEYWORD: u32 = 6;

impl Checker {
    /// Checks a module.
    pub fn hoist_module(&mut self, module: &Module) {
        let file = self.file;
        for (name, index, exported) in self.module_namespaces(module) {
            if exported {
                self.modules[file].namespaces.insert(name, index);
            }
        }
        let mut items: Vec<Hoisted<'_>> = Vec::new();
        for item in &module.body {
            match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => items.push(Hoisted::Decl(decl)),
                ModuleItem::Stmt(stmt) => items.extend(lone_types(stmt).into_iter().map(Hoisted::Decl)),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => items.push(Hoisted::Decl(&export.decl)),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                    items.push(Hoisted::Default(&export.decl));
                }
                ModuleItem::ModuleDecl(_) => {}
            }
        }
        for item in &module.body {
            if let ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) = item
                && let Some((_, _, span)) = crate::merging::declared_type_name(&Hoisted::Decl(&export.decl))
            {
                self.declared.exported_names.insert((file, span.lo));
            }
            if let ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) = item
                && let Decl::Var(var) = &export.decl
            {
                let mut names = Vec::new();
                for declarator in &var.decls {
                    crate::patterns::pattern_names(&declarator.name, &mut names);
                }
                self.declared.exported_names.extend(names.into_iter().map(|(_, span)| (file, span.lo)));
            }
        }
        self.record_last_assigned(module);
        self.bind_early_aliases(module);
        self.hoist_all(&items);
        let stmts = module.body.iter().filter_map(|item| match item {
            ModuleItem::Stmt(stmt) => Some(stmt),
            ModuleItem::ModuleDecl(_) => None,
        });
        self.record_expandos(&items, stmts);
        self.bind_import_aliases(module);
    }

    /// Declares what the declarations of a list bind before its statements run: first every type name, so a
    /// signature may name a type declared further down; then the types, in order; then the values.
    pub(crate) fn hoist_all(&mut self, items: &[Hoisted<'_>]) {
        let keys = items.iter().filter_map(|item| match item {
            Hoisted::Decl(Decl::Var(var)) if var.kind == VarDeclKind::Const => Some(var.decls.iter()),
            _ => None,
        });
        let declarators: Vec<&rtc_swc::ast::VarDeclarator> = keys.flatten().collect();
        let own = declarators.iter().filter_map(|declarator| self.key_of_const(declarator)).collect::<Vec<_>>();
        let parts = declarators.iter().flat_map(|declarator| crate::constant_parts::keys_of_parts(declarator));
        let pending = own.into_iter().chain(parts).collect();
        let consts = declarators.into_iter().filter_map(crate::enum_constants::constant_of).collect();
        let outer = std::mem::replace(&mut self.declared.pending_keys, pending);
        let outer_consts = std::mem::replace(&mut self.declared.pending_consts, consts);
        self.hoist_scope(items);
        self.declared.pending_keys = outer;
        self.declared.pending_consts = outer_consts;
    }

    fn hoist_scope(&mut self, items: &[Hoisted<'_>]) {
        let early_queries = self.declared.early_queries;
        self.group_interfaces(items);
        self.pair_class_interfaces(items);
        self.group_enums(items);
        self.check_circular_bases(items);
        self.record_recursive_aliases(items);
        self.check_type_declarations(items);
        // A later declaration of an interface names the type and the generic its first one declares.
        let firsts: Vec<&Hoisted<'_>> = items.iter().filter(|item| !self.is_later_hoisted(item)).collect();
        for item in firsts {
            if let Some(name) = item.type_name() {
                self.declare_type(name, well_known::ERROR);
                if let Some((params, span)) = self.generic_of(item) {
                    let ids = self.type_param_list(params);
                    let generic = self.generic_id(span, name, ids.clone());
                    self.declare_generic(name, ids, generic);
                }
            }
        }
        // While types are built, a reference to a generic type stays an instance, so a recursive one stays finite.
        let building = std::mem::replace(&mut self.building_types, true);
        // A type that names one declared further down reads its placeholder on the first pass: the types are
        // resolved again until none changes, a pass per declaration at most, so a chain of references settles and
        // a recursive type stops at that depth.
        // Only the last pass reports what it finds: the earlier ones read placeholders.
        let mut previous: Vec<TypeId> = Vec::new();
        let first = self.diagnostics.len();
        let outer = self.declared.unfit_arguments.take();
        for _ in 0..=items.len() {
            let begin = self.diagnostics.len();
            self.declared.unfit_arguments = Some(Vec::new());
            let current: Vec<TypeId> = items.iter().filter_map(|item| self.hoist_type(item)).collect();
            let settled = current == previous;
            previous = current;
            self.diagnostics.drain(first..begin);
            if settled {
                break;
            }
        }
        let waiting = std::mem::replace(&mut self.declared.unfit_arguments, outer).unwrap_or_default();
        self.check_unfit_arguments(waiting);
        let settled = first..self.diagnostics.len();
        self.building_types = building;
        self.bound_met();
        self.check_circular_aliases(items);
        for item in items {
            match item {
                Hoisted::Decl(decl) => self.hoist_decl(decl),
                Hoisted::Default(decl) => self.hoist_default(decl),
            }
        }
        if self.declared.early_queries != early_queries {
            self.read_queries_again(items, settled);
        }
    }

    /// Builds again the types and the signatures of a list of declarations, whose `typeof`s read values declared
    /// further down. What building the types reported, at `reported`, is reported again.
    fn read_queries_again(&mut self, items: &[Hoisted<'_>], reported: std::ops::Range<usize>) {
        self.diagnostics.drain(reported);
        let file = self.file;
        self.deferred_reads_done.retain(|(module, ..), _| *module != file);
        for item in items {
            self.hoist_type(item);
        }
        let mut typed: Vec<usize> = Vec::new();
        for item in items {
            match item {
                Hoisted::Decl(Decl::Fn(function)) => {
                    let Some(index) = self.lookup_local(&function.ident.sym) else { continue };
                    if self.symbols[index].kind != SymbolKind::Function {
                        continue;
                    }
                    if typed.contains(&index) {
                        self.add_overload(index, &function.function);
                    } else {
                        self.symbols[index].ty = self.declared_signature(&function.function);
                        typed.push(index);
                    }
                }
                Hoisted::Decl(Decl::Class(class)) => {
                    let id = self.class_id(class.ident.span, &class.ident.sym);
                    if let Some(index) = self.lookup_local(&class.ident.sym) {
                        self.symbols[index].ty = self.classes[id as usize].value;
                    }
                }
                _ => {}
            }
        }
    }

    /// A class whose base is a call (`extends mixin()`) learns it once the values the call reads have their types:
    /// the functions of its own module, and the modules checked before it.
    fn rebuild_called_bases(&mut self, module: &Module) {
        for item in &module.body {
            let decl = match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => decl,
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
                _ => continue,
            };
            if let Decl::Class(class) = decl
                && matches!(class.class.super_class.as_deref(), Some(rtc_swc::ast::Expr::Call(_)))
            {
                self.hoist_type(&Hoisted::Decl(decl));
            }
        }
    }

    /// Records the body of a generic type declaration in the interner.
    fn set_body(&mut self, item: &Hoisted<'_>, body: TypeId) {
        if let (Some(name), Some((params, span))) = (item.type_name(), self.generic_of(item)) {
            let ids = self.type_param_list(params);
            let generic = self.generic_id(span, name, ids);
            self.set_generic_body(generic, body);
        }
    }

    /// The type of a class whose base was found to have members of a type it does not declare, before its bodies are
    /// checked.
    fn rebuild_derived(&mut self, item: &Hoisted<'_>, id: u32) {
        let base = self.classes[id as usize].base;
        if base.is_some_and(|base| self.declared.inferred_classes.contains(&base)) {
            self.declared.inferred_classes.insert(id);
            self.build_silently(|c| {
                c.hoist_type(item);
            });
        }
    }

    /// The type of a class whose methods were found to return something, once its bodies are checked: the code after it
    /// reads what they return.
    fn rebuild_inferred(&mut self, item: &Hoisted<'_>, id: u32, class: &rtc_swc::ast::Class) {
        if self.has_inferred_members(class) {
            self.declared.inferred_classes.insert(id);
            self.build_silently(|c| {
                c.hoist_type(item);
            });
        }
    }

    /// Builds class `id` again, once the types of members it does not declare are known.
    pub(crate) fn rebuild_class(&mut self, id: u32, class: &rtc_swc::ast::Class) {
        self.build_silently(|c| {
            c.build_class(id, class);
        });
    }

    /// Runs `build` for the types it makes again: what it reports was reported the first time.
    fn build_silently(&mut self, build: impl FnOnce(&mut Self)) {
        let building = std::mem::replace(&mut self.building_types, true);
        let reported = self.diagnostics.len();
        build(self);
        self.diagnostics.truncate(reported);
        self.building_types = building;
        self.bound_met();
    }

    /// The type parameters and the span of the name of a declaration whose references stay instances until something
    /// reads them: a generic type, a class, an interface, or an alias that names itself.
    fn generic_of<'a>(&self, item: &Hoisted<'a>) -> Option<(Option<&'a rtc_swc::ast::TsTypeParamDecl>, Span)> {
        match item {
            Hoisted::Decl(Decl::TsTypeAlias(alias)) if alias.type_params.is_none() => {
                let recursive = self.declared.recursive_aliases.contains(&(self.file, alias.id.span.lo));
                recursive.then_some((None, alias.id.span))
            }
            _ => item.generic(),
        }
    }

    /// Whether messages write `ty` by the name that `item`, its declaration, gives it.
    fn names_type(&self, item: &Hoisted<'_>, ty: TypeId) -> bool {
        // The union a template literal type makes keeps no alias name: messages write its members.
        let template = matches!(item, Hoisted::Decl(Decl::TsTypeAlias(alias))
            if matches!(alias.type_ann.as_ref(), rtc_swc::ast::TsType::TsLitType(l) if matches!(l.lit, rtc_swc::ast::TsLit::Tpl(_))));
        // Another name for a type that has one, `type B = A`, changes no message either.
        let renamed = matches!(item, Hoisted::Decl(Decl::TsTypeAlias(alias))
            if matches!(alias.type_ann.as_ref(), rtc_swc::ast::TsType::TsTypeRef(_)) && self.types.name(ty).is_some());
        // A function type of the program is the same type as one of the library, `VoidFunction`, and has no such name.
        let bare = crate::library::is_library_file(self.file)
            && matches!(self.types.get(ty), Type::Object { properties, .. } if properties.is_empty());
        // The names that the compiler writes for the types of the server functions are not in the program.
        let made = self.modules.get(self.file).is_some_and(|module| module.name == crate::FUNCTIONS);
        !template && !renamed && !bare && !made && self.types.takes_name(ty)
    }

    /// Declares the type an alias or an interface names, and gives it.
    fn hoist_type(&mut self, item: &Hoisted<'_>) -> Option<TypeId> {
        let class = match item {
            Hoisted::Decl(Decl::Class(c)) => Some((c.ident.span, &*c.ident.sym, &c.class)),
            Hoisted::Default(DefaultDecl::Class(c)) => {
                let (span, name) = default_class_name(c);
                Some((span, name, &c.class))
            }
            _ => None,
        };
        if let Some((span, name, class)) = class {
            let id = self.class_id(span, name);
            let ty = self.with_type_params(class.type_params.as_deref(), |c| c.build_class(id, class));
            self.declare_type(name, ty);
            self.set_body(item, ty);
            return Some(ty);
        }
        let (name, ty) = match item {
            // A later declaration of an enum adds to the one its first one builds.
            Hoisted::Decl(Decl::TsEnum(decl)) if self.is_later_enum(decl) => return None,
            Hoisted::Decl(Decl::TsEnum(decl)) => (&decl.id.sym, self.enum_type(decl)),
            Hoisted::Decl(Decl::TsTypeAlias(alias)) => {
                (&alias.id.sym, self.with_type_params(alias.type_params.as_deref(), |c| c.resolve(&alias.type_ann)))
            }
            // A later declaration of an interface adds to the type its first one builds.
            Hoisted::Decl(Decl::TsInterface(interface)) | Hoisted::Default(DefaultDecl::TsInterfaceDecl(interface))
                if self.is_later_interface(interface) || self.joins_class(interface) =>
            {
                return None;
            }
            Hoisted::Decl(Decl::TsInterface(interface)) | Hoisted::Default(DefaultDecl::TsInterfaceDecl(interface)) => {
                (
                    &interface.id.sym,
                    self.with_type_params(interface.type_params.as_deref(), |c| c.declared_interface_type(interface)),
                )
            }
            _ => return None,
        };
        self.declare_type(name, ty);
        self.set_body(item, ty);
        if let Hoisted::Decl(Decl::TsTypeAlias(alias)) = item
            && crate::type_ops::uses_operators(&alias.type_ann)
        {
            self.declare_deferred(name, alias.type_params.as_deref().cloned(), (*alias.type_ann).clone());
        }
        // `{}` is what is left of `unknown` without `null`: no empty type of the environment gives it a name.
        if self.names_type(item, ty) && !(self.is_environment() && self.types.is_empty_object(ty)) {
            let shown = self.shown_name(name);
            if self.is_own_declaration() {
                self.types.set_library_name(ty, shown);
            } else {
                self.types.set_name(ty, shown);
            }
        }
        Some(ty)
    }

    /// Declares the statements' declarations, as [`Self::hoist_all`] does.
    pub(crate) fn hoist_stmts<'a>(&mut self, stmts: impl Iterator<Item = &'a Stmt> + Clone) {
        let mut items: Vec<Hoisted<'a>> = Vec::new();
        for stmt in stmts.clone() {
            match stmt {
                Stmt::Decl(decl) => items.push(Hoisted::Decl(decl)),
                _ => items.extend(lone_types(stmt).into_iter().map(Hoisted::Decl)),
            }
        }
        self.hoist_all(&items);
        self.record_expandos(&items, stmts);
    }

    /// The value an `export default` declaration binds in its module, when it has a name.
    fn hoist_default(&mut self, decl: &DefaultDecl) {
        match decl {
            DefaultDecl::Class(class) => {
                let id = self.class_expr_id(class);
                self.record_late_class(id, &class.class);
                if let Some(ident) = &class.ident {
                    let id = self.class_id(ident.span, &ident.sym);
                    let value = self.classes[id as usize].value;
                    self.declare(&ident.sym, value, SymbolKind::Class, ident.span);
                }
            }
            // The overloads of a default function and its implementation declare one name.
            DefaultDecl::Fn(function) => {
                if let Some(ident) = &function.ident
                    && self.lookup_local(&ident.sym).is_none_or(|i| self.symbols[i].kind == SymbolKind::Function)
                {
                    self.hoist_function(&rtc_swc::ast::FnDecl {
                        ident: ident.clone(),
                        declare: false,
                        function: function.function.clone(),
                    });
                }
            }
            DefaultDecl::TsInterfaceDecl(_) => {}
        }
    }

    /// Checks the statements of a module whose declarations are hoisted and whose imports are bound here.
    pub fn check_module(&mut self, module: &Module) {
        self.declared.module_start = module.body.first().map_or(module.span.lo, |item| item.span().lo);
        self.find_sql_module();
        self.check_export_assignment(module);
        self.check_syntax_rules(module);
        self.check_target_places(module);
        self.type_namespace_imports();
        self.rebuild_called_bases(module);
        let functions: Vec<Option<&rtc_swc::ast::FnDecl>> = module
            .body
            .iter()
            .map(|item| match item {
                ModuleItem::Stmt(Stmt::Decl(Decl::Fn(function))) => Some(function),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
                    Decl::Fn(function) => Some(function),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        self.check_overloads(&functions);
        self.check_import_conflicts(module);
        self.check_import_aliases(module);
        self.check_type_names(module);
        let statements = module.body.iter().filter_map(|item| match item {
            ModuleItem::Stmt(stmt) => Some(stmt),
            ModuleItem::ModuleDecl(_) => None,
        });
        self.declared.auto_lets.assigned_names.push(assigned_names(statements));
        for item in &module.body {
            match item {
                ModuleItem::Stmt(stmt) => self.check_stmt(stmt),
                ModuleItem::ModuleDecl(decl) => {
                    let earlier = self.earlier_stars(module, decl.span());
                    self.check_module_decl(decl, &earlier);
                }
            }
        }
        self.declared.auto_lets.assigned_names.pop();
        self.check_ambient_values(module);
        self.check_sql(module);
    }

    /// `export =` in a module with other exports (TS2309).
    fn check_export_assignment(&mut self, module: &Module) {
        let assignment = module.body.iter().find_map(|item| match item {
            ModuleItem::ModuleDecl(ModuleDecl::TsExportAssignment(export)) => Some(export.span),
            _ => None,
        });
        let others = module.body.iter().any(|item| {
            matches!(
                item,
                ModuleItem::ModuleDecl(
                    ModuleDecl::ExportDecl(_)
                        | ModuleDecl::ExportNamed(_)
                        | ModuleDecl::ExportDefaultDecl(_)
                        | ModuleDecl::ExportDefaultExpr(_)
                        | ModuleDecl::ExportAll(_)
                )
            )
        });
        if let Some(span) = assignment
            && others
        {
            let message = "An export assignment cannot be used in a module with other exported elements.".to_owned();
            self.report_official(2309, span, message);
        }
    }

    /// `export default expr`: a name exports all it means, a type alone too; another expression, its value.
    fn check_default_expression(&mut self, expr: &rtc_swc::ast::Expr) {
        if let rtc_swc::ast::Expr::Ident(name) = expr
            && self.lookup(&name.sym).is_none_or(|s| self.symbols[s].kind == SymbolKind::TypeImport)
            && self.lookup_type_name(&name.sym).is_some()
        {
            return;
        }
        let ty = self.check_expr(expr, None);
        if !matches!(expr, rtc_swc::ast::Expr::Ident(name) if self.lookup(&name.sym).is_some()) {
            self.set_default_type(ty);
        }
    }

    /// The modules the `export *`s of a module name before the declaration at `at`.
    fn earlier_stars(&self, module: &Module, at: Span) -> Vec<usize> {
        let sources = module.body.iter().filter_map(|item| match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(all)) if all.span.lo < at.lo => Some(&all.src),
            _ => None,
        });
        sources.filter_map(|src| self.links.target(self.file, &src.value.to_string_lossy())).collect()
    }

    fn check_module_decl(&mut self, decl: &ModuleDecl, earlier: &[usize]) {
        match decl {
            ModuleDecl::ExportDecl(export) => self.check_decl(&export.decl),
            ModuleDecl::ExportDefaultExpr(export) => self.check_default_expression(&export.expr),
            ModuleDecl::ExportDefaultDecl(export) => self.check_default(&export.decl),
            ModuleDecl::TsExportAssignment(export) => self.check_default_expression(&export.expr),
            ModuleDecl::ExportNamed(named) if named.src.is_none() => self.check_local_exports(named),
            // A module another one re-exports from must be in the program (TS2307), and a name it re-exports
            // must be one it exports (TS2305) and must not come back to itself (TS2303).
            ModuleDecl::ExportNamed(rtc_swc::ast::NamedExport {
                src: Some(src), specifiers, type_only, with, ..
            }) => {
                self.check_import_attributes(*type_only, with.as_deref(), src.span);
                let Some(target) = self.resolve_source(src) else { return };
                for specifier in specifiers {
                    match specifier {
                        ExportSpecifier::Named(named) if !self.is_circular_alias(named.span.lo) => {
                            if let ModuleExportName::Ident(ident) = &named.orig {
                                self.check_reexported(target, src, ident);
                            }
                        }
                        ExportSpecifier::Namespace(_) => self.check_star_source(target, src),
                        _ => {}
                    }
                }
            }
            ModuleDecl::ExportAll(rtc_swc::ast::ExportAll { src, type_only, with, span }) => {
                self.check_import_attributes(*type_only, with.as_deref(), src.span);
                if let Some(target) = self.resolve_source(src) {
                    self.check_star_source(target, src);
                    self.check_star_conflicts(earlier, target, *span);
                }
            }
            _ => {}
        }
    }

    /// An export list of the module's own names: `export type { A }` takes a type or a value (TS2304 or TS2552), and
    /// `export { a }` a value, or a type when the name is only one.
    fn check_local_exports(&mut self, named: &rtc_swc::ast::NamedExport) {
        self.check_duplicate_exports(named);
        for specifier in &named.specifiers {
            let ExportSpecifier::Named(specifier) = specifier else { continue };
            let ModuleExportName::Ident(ident) = &specifier.orig else { continue };
            if named.type_only {
                self.export_type_name(ident);
            } else if !specifier.is_type_only {
                self.export_name(ident);
            }
        }
    }

    /// TS2300 at each name an `export { … }` lists twice under one exported name.
    fn check_duplicate_exports(&mut self, named: &rtc_swc::ast::NamedExport) {
        let exported: Vec<(String, Span)> = named
            .specifiers
            .iter()
            .filter_map(|s| match s {
                ExportSpecifier::Named(spec) => {
                    let name = spec.exported.as_ref().unwrap_or(&spec.orig);
                    match name {
                        ModuleExportName::Ident(ident) => Some((ident.sym.to_string(), ident.span)),
                        ModuleExportName::Str(s) => Some((s.value.to_string_lossy().into_owned(), s.span)),
                    }
                }
                _ => None,
            })
            .collect();
        for (name, span) in &exported {
            if exported.iter().filter(|(n, _)| n == name).count() > 1 {
                self.report_official(2300, *span, format!("Duplicate identifier '{name}'."));
            }
        }
    }

    /// Types the value the module exports as its default (`export default` of an expression, or `export =`).
    fn set_default_type(&mut self, ty: TypeId) {
        let ty = self.types.widen(ty);
        let default = self.modules.get(self.file).and_then(|m| m.exports.get("default")).cloned();
        if let Some(crate::modules::Export::Local { value: Some(symbol), .. }) = default {
            self.symbols[symbol].ty = ty;
        }
    }

    /// A name `export { name } from` re-exports from module `target`: TS2305 (or TS2614) when that module does not
    /// export it.
    fn check_reexported(&mut self, target: usize, src: &rtc_swc::ast::Str, name: &rtc_swc::ast::Ident) {
        if self.exported(target, &name.sym, 0).is_none() && !self.modules[target].namespaces.contains_key(&*name.sym) {
            let module_name = src.value.to_string_lossy().into_owned();
            let has_default = &*name.sym != "default" && self.exported(target, "default", 0).is_some();
            let (official, message) = crate::modules::missing_export(&module_name, &name.sym, has_default);
            self.report_official(official, name.span, message);
        }
    }

    /// A name an `export { … }` lists: it must exist, and exporting it is no read, so it needs no assignment.
    fn export_name(&mut self, ident: &rtc_swc::ast::Ident) {
        if self.check_exported_global(ident) {
            return;
        }
        // A name that is only a type (an imported interface) exports that type.
        if self.lookup(&ident.sym).is_none() && self.lookup_type_name(&ident.sym).is_none() {
            self.read_name(ident);
        }
    }

    /// Declares the value a declaration binds: a function with its signature, a class, and `let` and `const` names
    /// in their temporal dead zone.
    pub(crate) fn hoist_decl(&mut self, decl: &Decl) {
        match decl {
            Decl::Fn(function) => self.hoist_function(function),
            Decl::Using(using) => self.hoist_decl(&Decl::Var(Box::new(crate::using::as_const(using)))),
            Decl::Var(var) => {
                let kind = if var.kind == VarDeclKind::Const { SymbolKind::Const } else { SymbolKind::Let };
                for declarator in &var.decls {
                    let mut names = Vec::new();
                    crate::patterns::pattern_names(&declarator.name, &mut names);
                    let alone = std::sync::Arc::new(VarDecl { decls: vec![declarator.clone()], ..VarDecl::clone(var) });
                    for (name, span) in names {
                        let index = self.declare(&name, well_known::ERROR, kind, span);
                        self.record_late(index, &alone);
                        self.record_late_value(index, &alone);
                        self.record_const_value(kind, declarator, index);
                    }
                }
            }
            Decl::Class(class) => {
                let id = self.class_id(class.ident.span, &class.ident.sym);
                let value = self.classes[id as usize].value;
                self.declare(&class.ident.sym, value, SymbolKind::Class, class.ident.span);
                self.record_late_class(id, &class.class);
            }
            Decl::TsEnum(decl) if self.is_later_enum(decl) => {}
            Decl::TsEnum(decl) => {
                let object = self.enum_object(decl);
                // A `const` enum is inlined where it is read, so it may be read before its declaration.
                let kind = if decl.is_const { SymbolKind::Function } else { SymbolKind::Enum };
                self.declare(&decl.id.sym, object, kind, decl.id.span);
            }
            // A namespace is `strict::namespace`; its name still resolves, so its uses are no unknown name.
            Decl::TsModule(module) => {
                if let rtc_swc::ast::TsModuleName::Ident(ident) = &module.id {
                    self.declare(&ident.sym, well_known::ERROR, SymbolKind::Function, ident.span);
                }
            }
            _ => {}
        }
    }

    /// Declares a function; declarations of one name in a row are its overloads, whose signatures make its type,
    /// the implementation's excluded.
    fn hoist_function(&mut self, function: &rtc_swc::ast::FnDecl) {
        let name: &str = &function.ident.sym;
        let is_function = |c: &Self, i: usize| c.symbols[i].kind == SymbolKind::Function && !c.is_enum(i);
        let previous = self.lookup_local(name).filter(|i| is_function(self, *i));
        let Some(index) = previous else {
            let ty = self.declared_signature(&function.function);
            let index = self.declare(name, ty, SymbolKind::Function, function.ident.span);
            self.record_late_function(index, function);
            if function.function.body.is_none() {
                self.overloaded.insert(index);
            }
            return;
        };
        self.add_overload(index, &function.function);
    }

    /// Adds the signature of another declaration of the function `index`; its implementation adds none.
    fn add_overload(&mut self, index: usize, function: &Function) {
        let ty = self.declared_signature(function);
        if function.body.is_some() {
            return;
        }
        self.symbols[index].ty = self.types.with_calls_of(self.symbols[index].ty, ty);
    }

    /// TS2391 for a function declaration without a body that the next statement does not continue with a
    /// declaration of the same name, and TS7010 for one without a return type.
    pub fn check_overloads(&mut self, decls: &[Option<&rtc_swc::ast::FnDecl>]) {
        for (i, decl) in decls.iter().enumerate() {
            let Some(function) = decl else { continue };
            if function.function.body.is_some() {
                continue;
            }
            let name: &str = &function.ident.sym;
            let continued = decls.get(i + 1).copied().flatten().is_some_and(|next| *next.ident.sym == *name);
            // A declaration file, or `declare function`, declares without implementing.
            if !continued && !self.ambient && !function.declare {
                // The implementation of another function right after it is taken for its own, misnamed (TS2389).
                let next = decls.get(i + 1).copied().flatten().filter(|next| next.function.body.is_some());
                if let Some(next) = next {
                    let message = format!("Function implementation name must be '{name}'.");
                    self.report_official(2389, next.ident.span, message);
                } else {
                    let message = "Function implementation is missing or not immediately following the declaration.";
                    self.report_official(2391, function.ident.span, message.to_owned());
                }
            }
            if function.function.return_type.is_none() {
                let message =
                    format!("'{name}', which lacks return-type annotation, implicitly has an 'any' return type.");
                self.report_numbered(codes::IMPLICIT_ANY, 7010, function.ident.span, message);
            }
        }
        for run in decls.chunk_by(|a, b| a.zip(*b).is_some_and(|(a, b)| a.ident.sym == b.ident.sym)) {
            let declared: Vec<_> = run.iter().flatten().map(|f| (&*f.function, f.ident.span)).collect();
            self.check_overloads_fit(&declared);
        }
    }

    /// The signature of a function from its annotations.
    pub(crate) fn first_call(&mut self, function: &Function) -> Signature {
        let type_params = self.type_param_list(function.type_params.as_deref());
        self.with_type_params(function.type_params.as_deref(), |c| {
            let params = function.params.iter().map(|param| {
                let taken = c.parameter(&param.pat, None);
                c.shaped_parameter(&param.pat, taken)
            });
            let params = params.collect();
            let params = crate::patterns::settle_defaults(&mut c.types, params);
            let ret = match &function.return_type {
                Some(t) => c.resolve(&t.type_ann),
                // What its body was found to return, once checked.
                None => c.declared.inferred_returns.get(&(c.file, function.span)).copied().unwrap_or(well_known::ERROR),
            };
            let inferred = c.declared.inferred_predicates.get(&(c.file, function.span)).copied();
            let predicate = c.predicate(function.return_type.as_deref(), &params).or(inferred);
            let this = c.declared_this(function);
            Signature { type_params, predicate, this, ..Signature::new(params, ret) }
        })
    }

    /// The type of a function from its annotations, before its body is checked.
    pub(crate) fn declared_signature(&mut self, function: &Function) -> TypeId {
        let signature = self.first_call(function);
        self.types.intern(Type::Object { properties: Vec::new(), calls: vec![signature] })
    }

    /// The type of a method of an object literal from its annotations.
    pub(crate) fn method_type(&mut self, function: &Function) -> TypeId {
        let signature = Signature { method: true, ..self.first_call(function) };
        self.types.intern(Type::Object { properties: Vec::new(), calls: vec![signature] })
    }

    /// A parameter's type: its annotation, else the type the context gives it, else the error type.
    pub(crate) fn parameter(&mut self, pat: &Pat, contextual: Option<&Parameter>) -> Parameter {
        match pat {
            Pat::Ident(binding) => {
                let ty = match (&binding.type_ann, contextual) {
                    (Some(annotation), _) => self.resolve(&annotation.type_ann),
                    (None, Some(context)) => context.ty,
                    (None, None) => well_known::ERROR,
                };
                Parameter { name: binding.id.sym.to_string(), ty, optional: binding.id.optional, rest: false }
            }
            Pat::Assign(assign) => Parameter { optional: true, ..self.parameter(&assign.left, contextual) },
            Pat::Rest(rest) => {
                let ty = rest.type_ann.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
                Parameter { name: crate::patterns::written_name(&rest.arg), ty, optional: false, rest: true }
            }
            // A destructured parameter has the type of its annotation, or the contextual one. A context of
            // `unknown` comes from a type parameter being inferred, which the official compiler infers from this
            // function itself; rt does not, and leaves the pattern untyped.
            _ => {
                let ty = match (pattern_annotation(pat), contextual) {
                    (Some(annotation), _) => self.resolve(&annotation.type_ann),
                    (None, Some(context)) if context.ty != well_known::UNKNOWN => context.ty,
                    (None, _) => well_known::ERROR,
                };
                Parameter { name: crate::patterns::written_name(pat), ty, optional: false, rest: false }
            }
        }
    }

    /// Checks the statements of a block in a new scope.
    pub fn check_block(&mut self, stmts: &[Stmt]) {
        let names = assigned_names(stmts.iter());
        self.declared.auto_lets.assigned_names.push(names);
        self.push_scope();
        self.hoist_stmts(stmts.iter());
        let functions: Vec<Option<&rtc_swc::ast::FnDecl>> = stmts
            .iter()
            .map(|stmt| match stmt {
                Stmt::Decl(Decl::Fn(function)) => Some(function),
                _ => None,
            })
            .collect();
        self.check_overloads(&functions);
        for stmt in stmts {
            self.check_stmt(stmt);
        }
        self.declared.auto_lets.assigned_names.pop();
        self.pop_scope();
    }

    pub(crate) fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Decl(decl) => self.check_decl(decl),
            Stmt::Expr(expr) => {
                // A `yield` whose value is dropped needs no type for it.
                if let rtc_swc::ast::Expr::Yield(value) = expr.expr.as_ref() {
                    self.yield_expr(value, Some(well_known::ERROR));
                    self.ir.expression(self.file, &expr.expr, well_known::ERROR);
                } else {
                    self.declared.lone_assignment = Some(expr.expr.span());
                    self.check_expr(&expr.expr, None);
                    self.apply_assertion(&expr.expr);
                    if self.is_never_call(&expr.expr) {
                        self.leave_path();
                    }
                }
            }
            Stmt::Block(block) => self.check_block(&block.stmts),
            Stmt::Return(ret) => {
                self.check_return(ret.span, ret.arg.as_deref());
                self.leave_path();
            }
            Stmt::If(branch) => self.check_if(branch),
            Stmt::While(looping) => self.check_while(&looping.test, &looping.body),
            Stmt::Switch(switch) => self.check_switch(switch),
            Stmt::For(looping) => self.check_for(looping),
            Stmt::DoWhile(looping) => self.check_do_while(&looping.test, &looping.body),
            Stmt::Break(jump) => self.jump(jump.label.as_ref().map(|l| &*l.sym), false),
            Stmt::Continue(jump) => self.jump(jump.label.as_ref().map(|l| &*l.sym), true),
            Stmt::ForIn(looping) => self.check_for_in(looping),
            Stmt::Labeled(labeled) => self.check_labelled(labeled),
            Stmt::Throw(throw) => {
                self.check_expr(&throw.arg, None);
                self.leave_path();
            }
            Stmt::Try(attempt) => self.check_try(attempt),
            Stmt::ForOf(looping) => self.check_for_of(looping),
            _ => {}
        }
    }

    pub(crate) fn bind_loop_variable(&mut self, var: &VarDecl, element: TypeId) {
        let kind = if var.kind == VarDeclKind::Const { SymbolKind::Const } else { SymbolKind::Let };
        for declarator in &var.decls {
            if let Pat::Ident(binding) = &declarator.name {
                let index = self.declare(&binding.id.sym, element, kind, binding.id.span);
                self.symbols[index].reached = true;
                self.mark_assigned(index);
            } else {
                // A pattern binds each of its names from the element (TS2451 for a name it repeats), and none is reached
                // before its place.
                let mut names = Vec::new();
                crate::patterns::pattern_names(&declarator.name, &mut names);
                for (name, span) in names {
                    let index = self.declare(&name, well_known::ERROR, kind, span);
                    self.mark_assigned(index);
                }
                self.bind_pattern(&declarator.name, element, Binding::Hoisted);
            }
        }
    }

    /// The type `element` of what a `for…of` with `head` takes from `source`: when that is an array literal of object
    /// literals, a pattern may give a default to a property they do not have.
    pub(crate) fn opened_elements(&mut self, head: &ForHead, source: &rtc_swc::ast::Expr, element: TypeId) -> TypeId {
        let (ForHead::VarDecl(var), rtc_swc::ast::Expr::Array(array)) = (head, crate::flow::unparenthesized(source))
        else {
            return element;
        };
        let Some(pattern @ Pat::Object(_)) = var.decls.first().map(|declarator| &declarator.name) else {
            return element;
        };
        let values: Vec<&rtc_swc::ast::Expr> = array.elems.iter().flatten().map(|value| &*value.expr).collect();
        if values.is_empty() || !values.iter().all(|value| matches!(value, rtc_swc::ast::Expr::Object(_))) {
            return element;
        }
        let mut opened = Vec::new();
        for value in values {
            let Some(ty) = self.ir.type_of(self.file, value) else { return element };
            opened.push(self.opened_by_pattern(pattern, value, ty));
        }
        self.types.union(&opened)
    }

    /// The value a `for…of` or `for…in` loop goes over, checked where the names a `let` or `const` head declares
    /// exist but are not yet reached: reading one there is TS2448, and TS7022 at the name it reads itself through.
    pub(crate) fn check_loop_source(&mut self, head: &ForHead, source: &rtc_swc::ast::Expr) -> TypeId {
        let ForHead::VarDecl(var) = head else { return self.check_expr(source, None) };
        if var.kind == VarDeclKind::Var {
            return self.check_expr(source, None);
        }
        self.push_scope();
        let mut declared = Vec::new();
        for declarator in &var.decls {
            let mut names = Vec::new();
            crate::patterns::pattern_names(&declarator.name, &mut names);
            for (name, span) in names {
                let index = self.declare(&name, well_known::ERROR, SymbolKind::Let, span);
                // Its value comes from the loop, never unassigned: only TS2448 applies.
                self.mark_assigned(index);
                declared.push((index, name, span));
            }
        }
        let ty = self.check_expr(source, None);
        self.pop_scope();
        self.report_own_reads(declared);
        for declarator in &var.decls {
            self.check_default_cycles(&[&declarator.name], false);
        }
        ty
    }

    /// The variables `pattern` declares without an annotation, none read yet: [`Self::report_own_reads`] takes them
    /// once their initializer is checked. One the initializer asserts has the type of the assertion.
    fn untyped_names(&mut self, pattern: &Pat, init: Option<&rtc_swc::ast::Expr>) -> Vec<(usize, String, Span)> {
        use rtc_swc::ast::Expr;
        let asserted = init
            .is_none_or(|init| matches!(crate::flow::unparenthesized(init), Expr::TsAs(_) | Expr::TsTypeAssertion(_)));
        if asserted || annotated(pattern) {
            return Vec::new();
        }
        let mut names = Vec::new();
        crate::patterns::pattern_names(pattern, &mut names);
        let found: Vec<(usize, String, Span)> =
            names.into_iter().filter_map(|(name, span)| self.lookup(&name).map(|index| (index, name, span))).collect();
        for (index, ..) in &found {
            self.declared.early_reads.remove(index);
            self.declared.initializing.push(*index);
        }
        found
    }

    /// TS7022 at each of `names`, of no type of their own, that was read while its value was checked.
    fn report_own_reads(&mut self, names: Vec<(usize, String, Span)>) {
        self.declared.initializing.retain(|index| names.iter().all(|(own, ..)| own != index));
        for (index, name, span) in names {
            if self.declared.early_reads.contains(&index) {
                self.report_own_type(&name, span);
            }
        }
    }

    /// The type of the elements a `for…of` loop over a value of type `iterated` reads.
    pub fn element_of(&mut self, iterated: TypeId) -> TypeId {
        if let Some(element) = self.iterated(iterated) {
            return element;
        }
        let iterated = self.types.expand(iterated);
        match self.types.get(iterated).clone() {
            Type::Array { element, .. } => element,
            Type::Tuple { elements, .. } => self.types.union(&elements),
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => well_known::STRING,
            Type::Union(members) => {
                let elements: Vec<TypeId> = members.iter().map(|m| self.element_of(*m)).collect();
                self.types.union(&elements)
            }
            Type::Intersection(members) => match self.types.constrained(&members) {
                known if known != iterated => self.element_of(known),
                _ => {
                    // A value of each member's is one of all of them.
                    let iterable: Vec<TypeId> = members.into_iter().filter(|member| self.iterable(*member)).collect();
                    let elements: Vec<TypeId> = iterable.into_iter().map(|member| self.element_of(member)).collect();
                    if elements.is_empty() { well_known::ERROR } else { self.types.intersect(&elements) }
                }
            },
            Type::Utility { .. } => match self.read_as(iterated) {
                known if known != iterated => self.element_of(known),
                _ => well_known::ERROR,
            },
            // A type parameter iterates as its constraint does.
            Type::Param(param) => match self.types.constraint(param) {
                Some(constraint) if constraint != iterated => self.element_of(constraint),
                _ => well_known::ERROR,
            },
            _ => well_known::ERROR,
        }
    }

    /// The parameter of signature `context` that the parameter at `index` of a function meets: the one at that
    /// position, or an element of a rest parameter it falls on.
    fn context_param(&mut self, context: &Signature, index: usize) -> Option<Parameter> {
        if let Some(param) = context.params.get(index).filter(|p| !p.rest) {
            // Whoever calls it may leave out an optional one.
            let is_left_out = param.optional && param.ty != well_known::ERROR;
            let ty = if is_left_out { self.types.union(&[param.ty, well_known::UNDEFINED]) } else { param.ty };
            return Some(Parameter { ty, ..param.clone() });
        }
        let rest_index = context.params.iter().position(|p| p.rest).filter(|r| *r <= index)?;
        let rest = &context.params[rest_index];
        let expanded = self.types.expand(rest.ty);
        let ty = match self.types.get(expanded).clone() {
            Type::Tuple { elements, shape, .. } => elements[shape.position(elements.len(), index - rest_index)?],
            _ => self.element_of(rest.ty),
        };
        Some(Parameter { ty, optional: true, rest: false, ..rest.clone() })
    }

    /// The type the signature `context` gives a rest parameter at `index`: its own rest parameter there or before, or a
    /// tuple of the parameters left.
    fn rest_context(&mut self, context: &Signature, index: usize) -> TypeId {
        let left = context.params.get(index..).unwrap_or_default();
        if let [only] = left
            && only.rest
        {
            return only.ty;
        }
        if left.is_empty()
            && let Some(rest) = context.params.last().filter(|param| param.rest)
        {
            let rest = self.types.expand(rest.ty);
            if let Type::Array { element, .. } = *self.types.get(rest) {
                // It takes what is left of that one.
                return self.types.intern(Type::Array { element, readonly: false });
            }
        }
        let whole = self.types.spread_params(context);
        self.types.tuple_of_params(whole.params.get(index..).unwrap_or_default())
    }

    /// The definite assignment of every symbol at this point, to restore later.
    pub(crate) fn assigned_now(&self) -> Vec<bool> {
        self.assigned_state()
    }

    /// Restores the definite assignment saved by [`Self::assigned_now`].
    pub(crate) fn restore_assigned_now(&mut self, state: &[bool]) {
        self.restore_assigned(state);
    }

    fn assigned_state(&self) -> Vec<bool> {
        self.symbols.iter().map(|s| s.assigned).collect()
    }

    fn restore_assigned(&mut self, state: &[bool]) {
        for (index, assigned) in state.iter().enumerate().take(self.symbols.len()) {
            self.set_assigned(index, *assigned);
        }
    }

    /// Takes the variable `index` as assigned here, or as not assigned.
    pub(crate) fn set_assigned(&mut self, index: usize, assigned: bool) {
        if self.symbols[index].assigned != assigned {
            self.symbols[index].assigned = assigned;
            self.sync_narrowing(index);
        }
    }

    /// Keeps the type a `let` is narrowed to in step with whether it is assigned: it holds `undefined` until then.
    fn sync_narrowing(&mut self, index: usize) {
        let Some(ty) = self.narrowed(index) else { return };
        let declared = self.symbols[index].ty;
        if self.needs_assignment(index) {
            let open = self.types.union(&[ty, well_known::UNDEFINED]);
            self.narrow_to(index, open);
        } else if self.symbols[index].assigned && !self.types.members(declared).contains(&well_known::UNDEFINED) {
            let given = self.types.without_undefined(ty);
            self.narrow_to(index, given);
        }
    }

    /// Checks the computed keys of an interface.
    fn check_computed_keys(&mut self, interface: &rtc_swc::ast::TsInterfaceDecl) {
        for member in &interface.body.body {
            let key = match member {
                rtc_swc::ast::TsTypeElement::TsPropertySignature(p) if p.computed => Some(&p.key),
                rtc_swc::ast::TsTypeElement::TsMethodSignature(m) if m.computed => Some(&m.key),
                _ => None,
            };
            // A key of a type is read out of the program's order: an enum declared later is no error.
            if let Some(key) = key {
                let building = std::mem::replace(&mut self.building_types, true);
                self.check_expr(key, None);
                self.building_types = building;
            }
        }
    }

    /// Checks a function and gives its name the type its body tells.
    pub(crate) fn check_function_declaration(&mut self, function: &rtc_swc::ast::FnDecl) {
        let f = &function.function;
        let ty = self.check_function_value(f, None, false);
        let ids = self.type_param_list(f.type_params.as_deref());
        let ty = self.generic_signature(ty, ids);
        let Some(index) = self.lookup(&function.ident.sym) else { return };
        if self.overloaded.contains(&index) {
            if f.body.is_some() {
                self.ir.implementation(self.file, f.span, ty);
            }
        } else {
            let ty = self.settled(&crate::late_returns::Inferred::Function(index), ty, true);
            self.symbols[index].ty = self.with_expandos(index, ty);
            self.check_function_cycle(index, &function.ident, crate::late_returns::block(f.body.as_ref()));
        }
    }

    fn check_decl(&mut self, decl: &Decl) {
        match decl {
            Decl::Var(var) => self.check_var(var),
            Decl::Using(using) => self.check_using(using),
            Decl::Fn(function) => self.check_function_declaration(function),
            // The enum's own initializers may read the members declared before them.
            Decl::TsEnum(decl) => {
                self.check_enum_name(decl);
                self.check_merged_enum(decl);
                self.reach_declaration(&decl.id);
                self.check_enum_initializers(decl);
            }
            Decl::TsInterface(interface) => {
                self.check_extends_list(interface);
                self.check_computed_keys(interface);
                self.with_type_params(interface.type_params.as_deref(), |c| {
                    c.check_interface_heritage(interface);
                    c.check_redeclared_properties(interface);
                    c.check_array_interface(interface);
                });
            }
            Decl::Class(class) => {
                self.reach_declaration(&class.ident);
                let id = self.class_id(class.ident.span, &class.ident.sym);
                // A `declare class` is ambient: its members have no bodies to ask for.
                let ambient = self.ambient;
                self.ambient = ambient || class.declare;
                self.rebuild_derived(&Hoisted::Decl(decl), id);
                self.check_class(id, &class.class, class.ident.span);
                self.check_class_redeclared(id, &class.class);
                self.ambient = ambient;
                self.rebuild_inferred(&Hoisted::Decl(decl), id, &class.class);
            }
            _ => {}
        }
    }

    /// An `export default` declaration: a class is reached, a function checked; the default export takes its type.
    fn check_default(&mut self, decl: &DefaultDecl) {
        match decl {
            DefaultDecl::Class(class) => {
                let id = self.class_expr_id(class);
                if let Some(ident) = &class.ident {
                    self.reach_declaration(ident);
                }
                let at = class.ident.as_ref().map_or(class.class.span, |i| i.span);
                self.rebuild_derived(&Hoisted::Default(decl), id);
                self.check_class(id, &class.class, at);
                self.rebuild_inferred(&Hoisted::Default(decl), id, &class.class);
                let default = self.modules.get(self.file).and_then(|m| m.exports.get("default")).cloned();
                if let Some(crate::modules::Export::Local { value: Some(symbol), .. }) = default {
                    self.symbols[symbol].ty = self.classes[id as usize].value;
                }
            }
            DefaultDecl::Fn(function) => {
                let f = &function.function;
                let ty = self.check_function_value(f, None, false);
                let ids = self.type_param_list(f.type_params.as_deref());
                let ty = self.generic_signature(ty, ids);
                let named = function.ident.as_ref().and_then(|ident| self.lookup_local(&ident.sym));
                let default = self.modules.get(self.file).and_then(|m| m.exports.get("default")).cloned();
                let unnamed = match default {
                    Some(crate::modules::Export::Local { value: Some(symbol), .. }) => Some(symbol),
                    _ => None,
                };
                let Some(symbol) = named.or(unnamed) else { return };
                let is_overload = f.body.is_none();
                if self.overloaded.contains(&symbol) && !is_overload {
                    self.ir.implementation(self.file, f.span, ty);
                } else if self.overloaded.contains(&symbol) {
                    self.add_overload(symbol, f);
                } else if is_overload && !self.ambient {
                    // The first signature of a function without a name.
                    self.symbols[symbol].ty = self.declared_signature(f);
                    self.overloaded.insert(symbol);
                } else {
                    self.symbols[symbol].ty = self.with_expandos(symbol, ty);
                }
            }
            DefaultDecl::TsInterfaceDecl(interface) => {
                self.with_type_params(interface.type_params.as_deref(), |c| c.check_array_interface(interface));
            }
        }
    }

    /// A `function` checked with what `this` is in it, its type parameters and its kind; its type, without the
    /// type parameters (`generic_signature` adds them).
    pub(crate) fn check_function_value(
        &mut self,
        f: &Function,
        contextual: Option<&Signature>,
        is_expression: bool,
    ) -> TypeId {
        // A function has a `this` of its own, also inside a computed name.
        let in_name = std::mem::replace(&mut self.declared.in_computed_name, false);
        let ty = self.function_value_type(f, contextual, is_expression);
        self.declared.in_computed_name = in_name;
        ty
    }

    fn function_value_type(&mut self, f: &Function, contextual: Option<&Signature>, is_expression: bool) -> TypeId {
        self.with_type_params(f.type_params.as_deref(), |c| {
            let this = c.declared_this(f);
            let given = this.or_else(|| c.contextual_this(f, contextual));
            let context = given.map_or(crate::binder::ThisContext::Implicit, crate::binder::ThisContext::Typed);
            c.push_this(context);
            let body = f.body.as_ref().map(|b| b.stmts.as_slice());
            c.function_kind =
                crate::lib_types::FunctionKind { is_async: f.is_async, is_generator: f.is_generator, is_expression };
            let ty = c.check_function(&f.params, body, f.return_type.as_deref(), contextual);
            c.pop_this();
            c.record_generator(f, ty);
            c.with_receiver(ty, given)
        })
    }

    /// A declarator that destructures: its value fits its annotation, or gives the names their types.
    fn check_var_pattern(&mut self, kind: VarDeclKind, declarator: &rtc_swc::ast::VarDeclarator) {
        let declared = pattern_annotation(&declarator.name).map(|t| self.resolve(&t.type_ann));
        if let Some(init) = &declarator.init {
            self.check_abstract_parts(&declarator.name, init);
        }
        let ty = match (&declarator.init, declared) {
            (Some(init), Some(target)) => {
                self.check_against(init, target, declarator.name.span(), false);
                target
            }
            (Some(init), None) => {
                let ty = self.destructured_init(&declarator.name, init);
                self.know_parts(&declarator.name, init);
                ty
            }
            (None, Some(target)) => target,
            (None, None) => well_known::ERROR,
        };
        if declared.is_some() {
            self.bind_annotated_pattern(&declarator.name, ty, Binding::Hoisted);
        } else {
            self.bind_pattern(&declarator.name, ty, Binding::Hoisted);
        }
        self.record_destructured_aliases(kind, declarator);
        if kind == VarDeclKind::Const {
            self.record_destructured_group(&declarator.name, ty);
        }
    }

    /// Whether the variable `name` of `var` is read where its assignments are not followed: exported, or ambient.
    fn is_seen_outside(&self, var: &VarDecl, name: &rtc_swc::ast::Ident) -> bool {
        let is_exported = self.declared.exported_names.contains(&(self.file, name.span.lo));
        var.declare || self.ambient || (is_exported && var.kind != VarDeclKind::Const)
    }

    /// TS7005 at such a variable when it has neither a type nor a value.
    fn report_untyped(&mut self, declarator: &rtc_swc::ast::VarDeclarator, name: &rtc_swc::ast::Ident) {
        if declarator.init.is_none() {
            let message = format!("Variable '{}' implicitly has an 'any' type.", name.sym);
            self.report_numbered(codes::IMPLICIT_ANY, 7005, name.span, message);
        }
    }

    /// `let x;` without a type, or `let x = null;`: its type comes from what its body assigns to it.
    fn record_auto_let(&mut self, declarator: &rtc_swc::ast::VarDeclarator, name: &str, index: usize) {
        let init = declarator.init.as_deref();
        if !crate::flow::gives_no_type(init) || declarator.definite {
            return;
        }
        let assigned = init.is_some()
            || self.declared.auto_lets.assigned_names.last().is_some_and(|names| names.iter().any(|n| n == name));
        self.declared.auto_lets.typed.insert(index, assigned);
    }

    /// The body of a function, a constructor or a static block, with the names it assigns anywhere known while it
    /// is checked (auto-typed `let`s read them).
    pub(crate) fn check_body(&mut self, stmts: &[Stmt]) {
        let names = assigned_names(stmts.iter());
        self.declared.auto_lets.assigned_names.push(names);
        self.check_block(stmts);
        self.declared.auto_lets.assigned_names.pop();
    }

    /// The point of a class or enum declaration: from here on its name may be read.
    pub fn reach_declaration(&mut self, name: &rtc_swc::ast::Ident) {
        if let Some(index) = self.lookup_local(&name.sym) {
            self.symbols[index].reached = true;
            self.mark_assigned(index);
        }
    }

    pub(crate) fn check_var(&mut self, var: &VarDecl) {
        for declarator in &var.decls {
            let names = self.untyped_names(&declarator.name, declarator.init.as_deref());
            let Pat::Ident(binding) = &declarator.name else {
                self.check_var_pattern(var.kind, declarator);
                // A name its own initializer reads has no type; one a default reads, only when that leads back to it.
                let read = declarator.init.as_deref().map(crate::default_cycles::read_for_type).unwrap_or_default();
                let in_defaults = crate::default_cycles::read_by_defaults(&declarator.name);
                let is_own = |(_, name, _): &(usize, String, Span)| read.contains(name) || !in_defaults.contains(name);
                self.report_own_reads(names.into_iter().filter(is_own).collect());
                self.check_default_cycles(&[&declarator.name], true);
                continue;
            };
            let declared = binding.type_ann.as_ref().map(|t| self.resolve(&t.type_ann));
            let (ty, given) = self.variable_type(var.kind, declarator, &binding.id, declared);
            self.report_own_reads(names);
            if let Some(index) = self.lookup(&binding.id.sym) {
                let body = declarator.init.as_deref().map_or(&[][..], crate::late_returns::body_of);
                self.check_function_cycle(index, &binding.id, body);
                let ty = self.settled(&crate::late_returns::Inferred::Function(index), ty, true);
                let empty = declared.is_none() && self.begins_empty(&binding.id, declarator.init.as_deref());
                let ty = if empty { self.follow_elements(index) } else { ty };
                if declared.is_none() && self.is_seen_outside(var, &binding.id) {
                    self.report_untyped(declarator, &binding.id);
                } else if var.kind == VarDeclKind::Let && declared.is_none() {
                    self.record_auto_let(declarator, &binding.id.sym, index);
                }
                // It has no type of its own, and starts with its value.
                let is_followed = self.declared.auto_lets.typed.contains_key(&index);
                let first = if declarator.init.is_some() { ty } else { well_known::UNDEFINED };
                let given = if is_followed { Some(first) } else { given };
                let ty = if is_followed { well_known::ERROR } else { ty };
                self.record_alias(var.kind, declarator, index);
                let ty = if declared.is_none() { self.with_expandos(index, ty) } else { ty };
                let symbol = &mut self.symbols[index];
                symbol.ty = ty;
                symbol.reached = true;
                // A definite assignment assertion (`let x!: T`) counts as an assignment, and so does `declare let`.
                let is_untyped = declared.is_none() && !self.declared.auto_lets.typed.contains_key(&index);
                if declarator.init.is_some() || is_untyped || declarator.definite || var.declare {
                    self.mark_assigned(index);
                }
                if let Some(init) = &declarator.init {
                    self.note_freshness(index, init);
                }
                self.narrow_initialized(given, index);
            }
        }
    }

    /// The type of the variable `name`, `declared` or taken from its value, and what it starts with when that says more.
    fn variable_type(
        &mut self,
        kind: VarDeclKind,
        declarator: &rtc_swc::ast::VarDeclarator,
        name: &rtc_swc::ast::Ident,
        declared: Option<TypeId>,
    ) -> (TypeId, Option<TypeId>) {
        let Some(init) = &declarator.init else { return (declared.unwrap_or(well_known::ERROR), None) };
        if let Some(target) = declared {
            let symbol = self.lookup(&name.sym);
            let is_expando = symbol.is_some_and(|symbol| self.check_annotated_expando(symbol, init, target, name.span));
            let given = if is_expando { None } else { Some(self.check_against(init, target, name.span, false)) };
            if self.pass_declared(init, target) {
                self.ir.given_as_is.insert(name.sym.to_string());
            }
            return (target, given);
        }
        self.name_class_value(&name.sym, init);
        self.name_function(&name.sym, name.span, init);
        self.know_written_type(&name.sym, init);
        let ty = self.check_expr(init, None);
        if kind == VarDeclKind::Const {
            return (ty, None);
        }
        let widened = self.widen_value(init, ty);
        // `let done = false` is a `boolean` that starts as `false`.
        (widened, (widened == well_known::BOOLEAN).then_some(ty))
    }

    /// A variable declared with a union type starts as the members of it that `value`, its initializer's, fits, and one
    /// that takes its type from its assignments as `value`.
    fn narrow_initialized(&mut self, value: Option<TypeId>, index: usize) {
        let is_union = matches!(self.types.get(self.symbols[index].ty), Type::Union(_) | Type::Boolean);
        let narrows = is_union || self.declared.auto_lets.typed.contains_key(&index);
        if let Some(value) = value.filter(|v| *v != well_known::ERROR && narrows) {
            self.narrow_assigned(index, value);
        }
    }

    /// `const C = class { … }`: the methods of the class read `C` as the class it names.
    fn name_class_value(&mut self, name: &str, init: &rtc_swc::ast::Expr) {
        if let rtc_swc::ast::Expr::Class(class) = crate::flow::unparenthesized(init)
            && let Some(symbol) = self.lookup(name)
        {
            let id = self.class_expr_id(class);
            self.symbols[symbol].ty = self.classes[id as usize].value;
            if class.ident.is_none() {
                name.clone_into(&mut self.classes[id as usize].name);
            }
        }
    }

    /// The type of the value an unannotated pattern destructures. An array literal without holes or spreads under an
    /// array pattern is a tuple of its widened elements, as in the official compiler: `let [a] = [1]` gives `a` the
    /// type `number`, not `number | undefined`.
    pub(crate) fn destructured_init(&mut self, pattern: &Pat, init: &rtc_swc::ast::Expr) -> TypeId {
        let ty = self.pattern_literal(pattern, init);
        let ty = if matches!(pattern, Pat::Object(_)) { self.read_literals(init, ty) } else { ty };
        if !crate::pattern_literals::is_empty(pattern) {
            self.check_pattern_literal(pattern, init);
        }
        self.opened_by_pattern(pattern, init, ty)
    }

    /// The type of an initializer as the shape of its pattern asks: a tuple for an array literal under an array
    /// pattern, also inside the literal's own parts and in each branch of `c ? a : b`.
    fn pattern_literal(&mut self, pattern: &Pat, init: &rtc_swc::ast::Expr) -> TypeId {
        let pattern = match pattern {
            Pat::Assign(assign) => assign.left.as_ref(),
            other => other,
        };
        if let (Pat::Array(_), rtc_swc::ast::Expr::Cond(cond)) = (pattern, crate::flow::unparenthesized(init)) {
            let ty = self.each_branch(cond, |c, branch| c.pattern_literal(pattern, branch));
            self.ir.expression(self.file, init, ty);
            return ty;
        }
        let (Pat::Array(pattern), rtc_swc::ast::Expr::Array(array)) = (pattern, init) else {
            return self.check_expr(init, None);
        };
        if !array.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) {
            return self.check_expr(init, None);
        }
        let elements: Vec<TypeId> = array
            .elems
            .iter()
            .flatten()
            .enumerate()
            .map(|(i, e)| {
                let ty = match pattern.elems.get(i) {
                    Some(Some(part)) => self.pattern_literal(part, &e.expr),
                    _ => self.check_expr(&e.expr, None),
                };
                self.types.widen(ty)
            })
            .collect();
        let tuple = self.types.tuple(elements, false, crate::tuples::TupleShape::default());
        self.ir.expression(self.file, init, tuple);
        tuple
    }

    /// The body of an arrow that is an expression: against the declared return type, or the type it returns.
    fn expression_body(
        &mut self,
        expr: &rtc_swc::ast::Expr,
        declared: Option<TypeId>,
        kind: crate::lib_types::FunctionKind,
    ) -> TypeId {
        if let Some(target) = declared {
            let target = self.return_target(kind, target);
            self.check_given(expr, target, expr.span(), kind.is_async.then_some(Awaiting::Returned));
            self.pass_declared(expr, target);
            return target;
        }
        self.undeclared_result(expr, kind, true)
    }

    /// The type of a value a function without an annotation returns: its literals stay where the context expects them.
    /// The only value it returns may give it a predicate.
    fn undeclared_result(
        &mut self,
        expr: &rtc_swc::ast::Expr,
        kind: crate::lib_types::FunctionKind,
        is_only: bool,
    ) -> TypeId {
        let (expected, literals) = self.returns.last().map(|r| (r.expected, r.literals)).unwrap_or_default();
        let ty = self.check_returning(|c| c.check_expr(expr, expected));
        if is_only {
            self.refine_parameter(expr, ty);
        }
        let ty = if kind.is_async { self.awaited(ty) } else { ty };
        let kept =
            literals == ResultLiterals::AsExpected && expected.is_some_and(|expected| self.context_keeps(expected, ty));
        if kept { ty } else { self.widen_value(expr, ty) }
    }

    /// A returned or yielded value against what the function must give: one that is awaited may be a promise of it. Each
    /// branch of a conditional is a value of its own.
    pub(crate) fn check_given(
        &mut self,
        arg: &rtc_swc::ast::Expr,
        target: TypeId,
        at: Span,
        awaiting: Option<Awaiting>,
    ) -> TypeId {
        let bare = crate::flow::unparenthesized(arg);
        if let rtc_swc::ast::Expr::Cond(cond) = bare {
            let ty = self.each_branch(cond, |c, branch| c.check_given(branch, target, branch.span(), awaiting));
            self.ir.expression(self.file, arg, ty);
            self.ir.expression(self.file, bare, ty);
            return ty;
        }
        // A literal is no promise: what does not fit is reported inside it, as in any other function.
        let literal = matches!(bare, rtc_swc::ast::Expr::Object(_) | rtc_swc::ast::Expr::Array(_));
        let Some(awaiting) = awaiting.filter(|_| !literal) else {
            return self.check_against(arg, target, at, false);
        };
        let ty = self.check_expr(arg, Some(target));
        let awaited = self.awaited_at(ty, at, awaiting);
        if !self.assignable(awaited, target) {
            let message = self.not_assignable(awaited, target, false);
            self.report(codes::NOT_ASSIGNABLE, at, message);
        }
        self.record_awaited(arg, (ty, awaited), target);
        ty
    }

    /// A value a constructor returns must fit the instance type of its class: TS2322 and TS2409 at the `return`
    /// otherwise.
    fn check_constructor_return(&mut self, arg: &rtc_swc::ast::Expr, instance: TypeId, at: Span) {
        let reported = self.diagnostics.len();
        let ty = self.check_against(arg, instance, at, false);
        // A literal has the type expected of it: its errors say whether it fits.
        let is_misfit =
            |error: &crate::Diagnostic| [codes::NOT_ASSIGNABLE, codes::EXCESS_PROPERTY].contains(&error.code);
        if self.assignable(ty, instance) && !self.diagnostics[reported..].iter().any(is_misfit) {
            return;
        }
        let message = "Return type of constructor signature must be assignable to the instance type of the class.";
        self.report_official(2409, at, message.to_owned());
    }

    /// Runs `check` over a value the innermost function returns.
    fn check_returning(&mut self, check: impl FnOnce(&mut Self) -> TypeId) -> TypeId {
        if let Some(function) = self.returns.last_mut() {
            function.returning = true;
        }
        let ty = check(self);
        if let Some(function) = self.returns.last_mut() {
            function.returning = false;
        }
        ty
    }

    fn check_return(&mut self, span: Span, arg: Option<&rtc_swc::ast::Expr>) {
        // Of two returned values neither tells what the function does.
        let is_only = self.returns.last().is_some_and(|context| !context.has_return);
        if let Some(context) = self.returns.last_mut() {
            context.has_return = true;
            context.refined = None;
        }
        let declared = self.returns.last().and_then(|r| r.declared);
        let kind = self.returns.last().map(|r| r.kind).unwrap_or_default();
        let keyword = Span { lo: span.lo, hi: span.lo + rtc_swc::common::BytePos(RETURN_KEYWORD) };
        // A bare `return` returns `undefined`, which the declared type must take.
        if let (Some(arg), Some(instance)) = (arg, self.returns.last().and_then(|r| r.instance)) {
            let keyword = Span { lo: span.lo, hi: span.lo + rtc_swc::common::BytePos(RETURN_KEYWORD) };
            self.check_constructor_return(arg, instance, keyword);
            return;
        }
        let Some(arg) = arg else {
            if let Some(target) = declared.map(|d| self.return_target(kind, d))
                && !self.assignable(well_known::UNDEFINED, target)
            {
                let message = self.not_assignable(well_known::UNDEFINED, target, false);
                self.report(codes::NOT_ASSIGNABLE, keyword, message);
            }
            return;
        };
        let ty = if let Some(target) = declared {
            let target = self.return_target(kind, target);
            self.check_given(arg, target, keyword, kind.is_async.then_some(Awaiting::Returned));
            self.pass_declared(arg, target);
            target
        } else {
            self.undeclared_result(arg, kind, is_only)
        };
        if let Some(context) = self.returns.last_mut() {
            context.returned.push(ty);
        }
    }

    /// Checks a function's parameters and body and returns its type. `contextual` is the signature the context
    /// expects, which types unannotated parameters; without it, an unannotated parameter is `type::implicit-any`
    /// (TS7006).
    pub fn check_function(
        &mut self,
        params: &[rtc_swc::ast::Param],
        body: Option<&[Stmt]>,
        return_type: Option<&TsTypeAnn>,
        contextual: Option<&Signature>,
    ) -> TypeId {
        let pats: Vec<&Pat> = params.iter().map(|p| &p.pat).collect();
        self.check_callable(&pats, body.map(Body::Block), return_type, contextual)
    }

    /// Checks parameters and a body of a function or an arrow and returns its type.
    pub fn check_callable(
        &mut self,
        params: &[&Pat],
        body: Option<Body<'_>>,
        return_type: Option<&TsTypeAnn>,
        contextual: Option<&Signature>,
    ) -> TypeId {
        // A function or an arrow in a derived constructor may run after `super()`: `this` there is no error.
        let super_pending = std::mem::replace(&mut self.super_pending, false);
        let fields = std::mem::take(&mut self.uninitialized_fields);
        let around = std::mem::take(&mut self.declared.members.fields_around);
        let ty = self.check_callable_body(params, body, return_type, contextual);
        self.uninitialized_fields = fields;
        self.declared.members.fields_around = around;
        self.super_pending = super_pending;
        ty
    }

    /// The annotation of a result: of a generator, and of an `async` function with a body.
    fn check_result_annotation(
        &mut self,
        kind: crate::lib_types::FunctionKind,
        annotation: &TsTypeAnn,
        target: TypeId,
        has_body: bool,
    ) {
        if kind.is_generator {
            self.check_generator_annotation(kind, annotation, target);
        }
        if has_body {
            self.check_async_annotation(kind, annotation, target);
        }
    }

    /// Checks the body of a function, whose narrowings end with it; gives back `context` with what it returns, and
    /// whether some path gets to the end of the body.
    pub(crate) fn in_function(
        &mut self,
        context: ReturnContext,
        check: impl FnOnce(&mut Self),
    ) -> (ReturnContext, bool) {
        // What one that runs later assigns is not assigned after it.
        let is_later = context.runs != BodyRuns::Here || context.kind.is_async || context.kind.is_generator;
        let (scope, marks) = (context.scope, self.declared.inner_marks.len());
        self.returns.push(context);
        let around = std::mem::replace(&mut self.exits.dead, false);
        let frames = self.narrowing.len();
        self.push_facts(Vec::new());
        check(self);
        self.narrowing.truncate(frames);
        if is_later {
            for index in self.declared.inner_marks.split_off(marks) {
                self.symbols[index].assigned &= self.symbols[index].depth >= scope;
            }
        }
        let ends = !std::mem::replace(&mut self.exits.dead, around);
        (self.returns.pop().expect("the function's return context"), ends)
    }

    /// The function type of `signature`.
    fn callable(&mut self, signature: Signature) -> TypeId {
        self.types.intern(Type::Object { properties: Vec::new(), calls: vec![signature] })
    }

    /// When the body of the function about to be checked runs.
    fn when_it_runs(&mut self, kind: crate::lib_types::FunctionKind) -> BodyRuns {
        let immediate = std::mem::take(&mut self.declared.immediate);
        let of_value = std::mem::take(&mut self.declared.members.of_value);
        match (immediate, of_value || kind.is_expression) {
            (true, _) => BodyRuns::Here,
            (false, true) => BodyRuns::AsValue,
            (false, false) => BodyRuns::Later,
        }
    }

    fn check_callable_body(
        &mut self,
        params: &[&Pat],
        body: Option<Body<'_>>,
        return_type: Option<&TsTypeAnn>,
        contextual: Option<&Signature>,
    ) -> TypeId {
        let kind = std::mem::take(&mut self.function_kind);
        let runs = self.when_it_runs(kind);
        let literals = std::mem::take(&mut self.declared.result_literals);
        self.check_optional_patterns(params, body.is_some());
        self.push_scope();
        let signature_params = self.bind_params(params, contextual);
        // The end of a getter that its setter gives a type is reported at its name.
        let paired = self.declared.getter_return.take();
        let declared = return_type.map(|t| self.resolve(&t.type_ann)).or(paired.map(|(ty, _)| ty));
        let declared_at = return_type.map(|t| t.type_ann.span()).or(paired.map(|(_, at)| at));
        let predicate = self.predicate(return_type, &signature_params);
        if let (Some(annotation), Some(target)) = (return_type, declared) {
            self.check_result_annotation(kind, annotation, target, body.is_some());
        }
        let of_generator = contextual.filter(|_| declared.is_none()).map(|c| c.ret);
        let expected_yield = of_generator.and_then(|ret| self.expected_yield(kind, ret));
        let expected_sent = of_generator.and_then(|ret| self.expected_sent(kind, ret));
        let expected = contextual.and_then(|c| self.expected_return(kind, c.ret));
        let context = ReturnContext {
            declared,
            expected_yield,
            expected_sent,
            expected,
            scope: self.scopes.len(),
            kind,
            runs,
            literals,
            start: body_start(body),
            frames: self.narrowing.len(),
            parameters: params.iter().map(|pat| self.named_parameter(pat)).collect(),
            ..ReturnContext::default()
        };
        let (expression_type, context, ends) = self.check_function_body(body, context);
        self.pop_scope();
        if let (Some(Body::Block(stmts)), Some(at), Some(target)) = (body, declared_at, declared)
            && !kind.is_generator
        {
            let target = self.return_target(kind, target);
            self.check_all_paths_return(stmts, at, target, ends);
        }
        let ret = match (declared, expression_type) {
            (Some(target), _) => target,
            (None, Some(ty)) => {
                let ty = self.returned_as(ty, context.expected);
                self.inferred_return(kind, ty, (well_known::NEVER, None))
            }
            (None, None) => self.block_return(body, &context, ends),
        };
        let ret = if declared.is_none() { self.declared.recursive_returns.named_result(ret) } else { ret };
        let predicate = predicate.or(context.refined.filter(|_| ret == well_known::BOOLEAN));
        self.callable(Signature { predicate, ..Signature::new(signature_params, ret) })
    }

    /// Checks `body` as that of the function `context` tells of: the type of one that is an expression, what is known of
    /// the function then, and whether its end is reached.
    fn check_function_body(
        &mut self,
        body: Option<Body<'_>>,
        context: ReturnContext,
    ) -> (Option<TypeId>, ReturnContext, bool) {
        let (declared, kind) = (context.declared, context.kind);
        let mut expression_type = None;
        let (context, ends) = self.in_function(context, |c| match body {
            Some(Body::Block(stmts)) => c.check_body(stmts),
            Some(Body::Expr(expr)) => expression_type = Some(c.expression_body(expr, declared, kind)),
            None => {}
        });
        (expression_type, context, ends)
    }

    /// The return type a block body without an annotation gives its function: the union of what it returns, `void`
    /// without a value, and `never` for a function expression with no `return` whose end is never reached.
    fn block_return(&mut self, body: Option<Body<'_>>, context: &ReturnContext, ends: bool) -> TypeId {
        let kind = context.kind;
        let unreachable_end = matches!(body, Some(Body::Block(_))) && !ends;
        let never = kind.is_expression && unreachable_end && !context.has_return;
        let nothing = if never { well_known::NEVER } else { well_known::VOID };
        // A function that returns values and whose end may be reached also returns `undefined` there.
        let mut returned = context.returned.clone();
        if !returned.is_empty() && !unreachable_end && !kind.is_generator {
            returned.push(well_known::UNDEFINED);
        }
        let returned = if returned.is_empty() { nothing } else { self.types.union(&returned) };
        let returned = if kind.is_generator { returned } else { self.returned_as(returned, context.expected) };
        let yielded = self.types.union(&context.yielded);
        let sent = match context.asked.as_slice() {
            [] => context.expected_sent,
            asked => Some(self.types.intersect(asked)),
        };
        self.inferred_return(kind, returned, (yielded, sent))
    }

    /// Checks the default of a parameter, which runs when the function is called, as its body does.
    fn in_parameters<T>(&mut self, check: impl FnOnce(&mut Self) -> T) -> T {
        self.declared.field_scopes.push(self.scopes.len());
        let given = check(self);
        self.declared.field_scopes.pop();
        given
    }

    /// Declares the parameters of a function in its scope and returns them for its signature.
    pub(crate) fn bind_params(&mut self, params: &[&Pat], contextual: Option<&Signature>) -> Vec<Parameter> {
        let mut signature_params = Vec::new();
        let has_value = params.iter().any(|param| matches!(param, Pat::Assign(_)));
        self.check_default_cycles(params, has_value);
        self.open_parameters(params);
        for (i, pat) in params.iter().enumerate() {
            let context = contextual.and_then(|c| self.context_param(c, i));
            let context = context.as_ref();
            let mut param = self.parameter(pat, context);
            if let (Pat::Rest(rest), Some(signature)) = (pat, contextual)
                && rest.type_ann.is_none()
            {
                param.ty = self.rest_context(signature, i);
            }
            match pat {
                Pat::Ident(binding) if binding.type_ann.is_none() && context.is_none() => {
                    let message = format!("Parameter '{}' implicitly has an 'any' type.", binding.id.sym);
                    let name = binding.id.span;
                    let at = self.declared.parameter_properties.get(&(self.file, name.lo)).copied().unwrap_or(name);
                    self.report(codes::IMPLICIT_ANY, at, message);
                }
                Pat::Rest(rest) if rest.type_ann.is_none() && contextual.is_none() => {
                    if let Pat::Ident(binding) = rest.arg.as_ref() {
                        let message = format!("Rest parameter '{}' implicitly has an 'any[]' type.", binding.id.sym);
                        let at = Span { lo: rest.dot3_token.lo, hi: rest.span.hi };
                        self.report_numbered(codes::IMPLICIT_ANY, 7019, at, message);
                    }
                }
                Pat::Assign(assign) => {
                    param.ty = self.in_parameters(|c| c.parameter_default(assign, param.ty, context.is_some()));
                }
                _ => {}
            }
            // An optional parameter (`b?`) may be absent: in the body it may be `undefined`.
            let bound = match pat {
                Pat::Ident(binding) if binding.id.optional && param.ty != well_known::ERROR => {
                    self.types.union(&[param.ty, well_known::UNDEFINED])
                }
                _ => param.ty,
            };
            self.check_pattern_cycle(pat);
            self.in_parameters(|c| c.bind_param(pat, bound, context.is_some()));
            self.record_destructured_group(pat, param.ty);
            signature_params.push(if contextual.is_none() { self.shaped_parameter(pat, param) } else { param });
            self.next_parameter();
        }
        self.close_parameters();
        crate::patterns::settle_defaults(&mut self.types, signature_params)
    }

    /// Declares the names of the parameter `pat` alone, without a type from the context.
    pub(crate) fn bind_alone(&mut self, pat: &Pat) {
        let mut ty = self.parameter(pat, None).ty;
        if let Pat::Assign(assign) = pat {
            ty = self.in_parameters(|c| c.parameter_default(assign, ty, false));
        }
        self.in_parameters(|c| c.bind_param(pat, ty, false));
    }

    /// The type of a parameter with a default: the default fits the annotation or the type the context gives, or gives
    /// the parameter its own type, widened.
    fn parameter_default(&mut self, assign: &rtc_swc::ast::AssignPat, ty: TypeId, has_context: bool) -> TypeId {
        self.on_default(&assign.right, |c| c.type_of_parameter(assign, ty, has_context))
    }

    fn type_of_parameter(&mut self, assign: &rtc_swc::ast::AssignPat, ty: TypeId, has_context: bool) -> TypeId {
        if annotated(&assign.left) {
            // As in a declaration, a default that does not fit is reported at the annotated name.
            let at = match assign.left.as_ref() {
                Pat::Ident(binding) => binding.id.span,
                other => other.span(),
            };
            self.check_against(&assign.right, ty, at, false);
            return ty;
        }
        if has_context {
            // The default takes the place of `undefined`, unless it may be `undefined` itself.
            let given = self.check_against(&assign.right, ty, assign.left.span(), false);
            let is_object = matches!(crate::flow::unparenthesized(&assign.right), rtc_swc::ast::Expr::Object(_));
            let stays = !is_object && self.types.members(given).contains(&well_known::UNDEFINED);
            return if stays { ty } else { self.types.without_undefined(ty) };
        }
        self.default_value(&assign.left, &assign.right)
    }

    /// Declares the names of parameter `pat` with type `ty`; a pattern with neither a type nor a context binds
    /// untyped elements (TS7031).
    fn bind_param(&mut self, pat: &Pat, ty: TypeId, has_context: bool) {
        // A default gives a type to a parameter without one.
        let (pat, has_context): (&Pat, bool) = match pat {
            Pat::Assign(assign) => (&assign.left, true),
            other => (other, has_context),
        };
        match pat {
            Pat::Ident(binding) => {
                self.declare(&binding.id.sym, ty, SymbolKind::Parameter, binding.id.span);
            }
            // A named rest parameter without a type is TS7019, not an untyped binding element.
            Pat::Rest(rest) if matches!(rest.arg.as_ref(), Pat::Ident(_)) => {
                self.bind_pattern(pat, ty, Binding::New(SymbolKind::Parameter));
            }
            _ if ty == well_known::ERROR && !has_context && !annotated(pat) => self.bind_untyped_pattern(pat),
            _ if annotated(pat) => self.bind_annotated_pattern(pat, ty, Binding::New(SymbolKind::Parameter)),
            _ => self.bind_pattern(pat, ty, Binding::New(SymbolKind::Parameter)),
        }
    }

    /// TS2366: a function whose return type does not take `undefined` must not reach the end of its body.
    fn check_all_paths_return(&mut self, stmts: &[Stmt], at: Span, target: TypeId, ends: bool) {
        if ends && target == well_known::NEVER {
            let message = "A function returning 'never' cannot have a reachable end point.";
            self.report_official(2534, at, message.to_owned());
            return;
        }
        let takes_undefined =
            matches!(self.types.get(target), Type::Void | Type::Undefined | Type::Unknown | Type::Error)
                || self.types.members(target).contains(&well_known::UNDEFINED);
        if takes_undefined || !ends {
            return;
        }
        // With no `return` of a value at all, the official compiler says so (TS2355); otherwise a path misses it.
        if stmts.iter().any(crate::class_check::returns_value) {
            let message = "Function lacks ending return statement and return type does not include 'undefined'.";
            self.report_numbered(codes::NOT_ALL_PATHS_RETURN, 2366, at, message.to_owned());
        } else {
            let message =
                "A function whose declared type is neither 'undefined', 'void', nor 'any' must return a value.";
            self.report_numbered(codes::NOT_ALL_PATHS_RETURN, 2355, at, message.to_owned());
        }
    }
}

/// The body of a function or of an arrow.
#[derive(Clone, Copy)]
pub enum Body<'a> {
    /// A block of statements.
    Block(&'a [Stmt]),
    /// The expression of an arrow.
    Expr(&'a rtc_swc::ast::Expr),
}

/// Where a body starts; past every place when it is empty or missing.
fn body_start(body: Option<Body<'_>>) -> rtc_swc::common::BytePos {
    match body {
        Some(Body::Block(stmts)) => stmts.first().map_or(rtc_swc::common::BytePos(u32::MAX), |s| s.span().lo),
        Some(Body::Expr(expr)) => expr.span().lo,
        None => rtc_swc::common::BytePos(u32::MAX),
    }
}

/// Whether a parameter's pattern has its own annotation.
pub(crate) fn annotated(pat: &Pat) -> bool {
    match pat {
        Pat::Assign(assign) => annotated(&assign.left),
        Pat::Ident(binding) => binding.type_ann.is_some(),
        _ => pattern_annotation(pat).is_some(),
    }
}

/// The annotation of a destructuring pattern.
pub(crate) fn pattern_annotation(pat: &Pat) -> Option<&TsTypeAnn> {
    match pat {
        Pat::Array(array) => array.type_ann.as_deref(),
        Pat::Object(object) => object.type_ann.as_deref(),
        _ => None,
    }
}

/// The types declared as the whole body of a branch, a loop or a label of `stmt`: no block holds them, so they are
/// declared where the statement is.
pub(crate) fn lone_types(stmt: &Stmt) -> Vec<&Decl> {
    let mut found = Vec::new();
    add_lone_types(stmt, &mut found);
    found
}

/// Adds to `out` the [`lone_types`] of `stmt`.
fn add_lone_types<'a>(stmt: &'a Stmt, out: &mut Vec<&'a Decl>) {
    let bodies: Vec<&'a Stmt> = match stmt {
        Stmt::If(branch) => {
            [Some(&branch.cons), branch.alt.as_ref()].into_iter().flatten().map(AsRef::as_ref).collect()
        }
        Stmt::While(looping) => vec![&looping.body],
        Stmt::DoWhile(looping) => vec![&looping.body],
        Stmt::For(looping) => vec![&looping.body],
        Stmt::ForIn(looping) => vec![&looping.body],
        Stmt::ForOf(looping) => vec![&looping.body],
        Stmt::Labeled(labeled) => vec![&labeled.body],
        _ => return,
    };
    for body in bodies {
        match body {
            Stmt::Decl(decl @ (Decl::TsTypeAlias(_) | Decl::TsInterface(_))) => out.push(decl),
            _ => add_lone_types(body, out),
        }
    }
}

/// A declaration of a list being hoisted.
#[derive(Clone, Copy)]
pub(crate) enum Hoisted<'a> {
    Decl(&'a Decl),
    Default(&'a DefaultDecl),
}

impl<'a> Hoisted<'a> {
    /// The type name it declares: a class's instance type (its members come with classes), an interface or an
    /// alias.
    /// The type parameters and the span of the name of a generic type declaration.
    fn generic(&self) -> Option<(Option<&'a rtc_swc::ast::TsTypeParamDecl>, Span)> {
        match self {
            Hoisted::Decl(Decl::Class(c)) => Some((c.class.type_params.as_deref(), c.ident.span)),
            Hoisted::Decl(Decl::TsInterface(i)) | Hoisted::Default(DefaultDecl::TsInterfaceDecl(i)) => {
                Some((i.type_params.as_deref(), i.id.span))
            }
            Hoisted::Decl(Decl::TsTypeAlias(a)) => a.type_params.as_deref().map(|p| (Some(p), a.id.span)),
            Hoisted::Default(DefaultDecl::Class(c)) => Some((c.class.type_params.as_deref(), default_class_name(c).0)),
            _ => None,
        }
    }

    fn type_name(&self) -> Option<&str> {
        match self {
            Hoisted::Decl(Decl::Class(class)) => Some(&class.ident.sym),
            Hoisted::Decl(Decl::TsInterface(interface)) | Hoisted::Default(DefaultDecl::TsInterfaceDecl(interface)) => {
                Some(&interface.id.sym)
            }
            Hoisted::Decl(Decl::TsTypeAlias(alias)) => Some(&alias.id.sym),
            Hoisted::Decl(Decl::TsEnum(e)) => Some(&e.id.sym),
            Hoisted::Default(DefaultDecl::Class(class)) => Some(default_class_name(class).1),
            _ => None,
        }
    }
}

/// The name a class exported by default declares and its span: `default`, which no other declaration can take, when it
/// has none.
pub(crate) fn default_class_name(class: &rtc_swc::ast::ClassExpr) -> (Span, &str) {
    class.ident.as_ref().map_or((class.class.span, DEFAULT_NAME), |ident| (ident.span, &*ident.sym))
}

/// The names the statements assign anywhere, as `assigned_in` reads them.
pub(crate) fn assigned_names<'a>(stmts: impl Iterator<Item = &'a Stmt>) -> Vec<String> {
    let mut names = Vec::new();
    for stmt in stmts {
        crate::flow::assigned_in(stmt, &mut names);
    }
    names
}
