//! Checking of declarations and statements (007 T005): hoisting, variables with their annotations, functions with
//! their parameters and returns, and the control flow of definite assignment.

use rtc_swc::ast::{
    Decl, DefaultDecl, ExportSpecifier, ForHead, Function, Module, ModuleDecl, ModuleExportName, ModuleItem, Pat, Stmt,
    TsTypeAnn, VarDecl, VarDeclKind,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, ReturnContext, SymbolKind};
use crate::codes;
use crate::flow::Fact;
use crate::intern::{Parameter, Signature, Type, TypeId, well_known};
use crate::patterns::Binding;
use crate::truthiness::Guarded;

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
        let items: Vec<Hoisted<'_>> = module
            .body
            .iter()
            .filter_map(|item| match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => Some(Hoisted::Decl(decl)),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => Some(Hoisted::Decl(&export.decl)),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => Some(Hoisted::Default(&export.decl)),
                _ => None,
            })
            .collect();
        for item in &module.body {
            if let ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) = item
                && let Some((_, _, span)) = crate::merging::declared_type_name(&Hoisted::Decl(&export.decl))
            {
                self.declared.exported_names.insert((file, span.lo));
            }
        }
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
        let pending = keys.flatten().filter_map(crate::enum_constants::key_of_const).collect();
        let outer = std::mem::replace(&mut self.declared.pending_keys, pending);
        self.hoist_scope(items);
        self.declared.pending_keys = outer;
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
        for _ in 0..=items.len() {
            let begin = self.diagnostics.len();
            let current: Vec<TypeId> = items.iter().filter_map(|item| self.hoist_type(item)).collect();
            let settled = current == previous;
            previous = current;
            self.diagnostics.drain(first..begin);
            if settled {
                break;
            }
        }
        let settled = first..self.diagnostics.len();
        self.building_types = building;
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
        // The union a template literal type makes keeps no alias name: messages write its members.
        let template = matches!(item, Hoisted::Decl(Decl::TsTypeAlias(alias))
            if matches!(alias.type_ann.as_ref(), rtc_swc::ast::TsType::TsLitType(l) if matches!(l.lit, rtc_swc::ast::TsLit::Tpl(_))));
        // Another name for a type that has one, `type B = A`, changes no message either.
        let renamed = matches!(item, Hoisted::Decl(Decl::TsTypeAlias(alias))
            if matches!(alias.type_ann.as_ref(), rtc_swc::ast::TsType::TsTypeRef(_)) && self.types.name(ty).is_some());
        if !template && !renamed && self.types.takes_name(ty) {
            self.types.set_name(ty, name);
        }
        Some(ty)
    }

    /// Declares the statements' declarations, as [`Self::hoist_all`] does.
    fn hoist_stmts<'a>(&mut self, stmts: impl Iterator<Item = &'a Stmt> + Clone) {
        let items: Vec<Hoisted<'a>> = stmts
            .clone()
            .filter_map(|stmt| match stmt {
                Stmt::Decl(decl) => Some(Hoisted::Decl(decl)),
                _ => None,
            })
            .collect();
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
                    && self.lookup_local(&ident.sym).is_none()
                {
                    let ty = self.declared_signature(&function.function);
                    let index = self.declare(&ident.sym, ty, SymbolKind::Function, ident.span);
                    let named = rtc_swc::ast::FnDecl {
                        ident: ident.clone(),
                        declare: false,
                        function: function.function.clone(),
                    };
                    self.record_late_function(index, &named);
                }
            }
            DefaultDecl::TsInterfaceDecl(_) => {}
        }
    }

    /// Checks the statements of a module whose declarations are hoisted and whose imports are bound here.
    pub fn check_module(&mut self, module: &Module) {
        self.declared.module_start = module.body.first().map_or(module.span.lo, |item| item.span().lo);
        self.check_export_assignment(module);
        self.check_syntax_rules(module);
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
                self.check_type_only_attributes(*type_only, with.as_deref(), src.span);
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
                self.check_type_only_attributes(*type_only, with.as_deref(), src.span);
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
    fn hoist_decl(&mut self, decl: &Decl) {
        match decl {
            Decl::Fn(function) => self.hoist_function(function),
            Decl::Using(using) => self.hoist_decl(&Decl::Var(Box::new(crate::using::as_const(using)))),
            Decl::Var(var) => {
                let kind = if var.kind == VarDeclKind::Const { SymbolKind::Const } else { SymbolKind::Let };
                for declarator in &var.decls {
                    let mut names = Vec::new();
                    crate::patterns::pattern_names(&declarator.name, &mut names);
                    let alone = std::rc::Rc::new(VarDecl { decls: vec![declarator.clone()], ..VarDecl::clone(var) });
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
        let previous = self.lookup_local(name).filter(|i| self.symbols[*i].kind == SymbolKind::Function);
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
        let mut calls = match self.types.get(self.symbols[index].ty) {
            Type::Object { calls, .. } => calls.clone(),
            _ => Vec::new(),
        };
        if let Type::Object { calls: own, .. } = self.types.get(ty) {
            calls.extend(own.iter().cloned());
        }
        self.symbols[index].ty = self.types.intern(Type::Object { properties: Vec::new(), calls });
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
            let implementation = decls[i + 1..]
                .iter()
                .map_while(|d| d.filter(|next| *next.ident.sym == *name))
                .find(|next| next.function.body.is_some());
            if let Some(implementation) = implementation {
                self.check_overload_fits(function, implementation);
            }
        }
    }

    /// TS2394: an overload's parameters and return must each relate to the implementation's in one direction or the
    /// other, a `void` return relating to any.
    fn check_overload_fits(&mut self, overload: &rtc_swc::ast::FnDecl, implementation: &rtc_swc::ast::FnDecl) {
        let (o, i) = (self.first_call(&overload.function), self.first_call(&implementation.function));
        let related = |checker: &mut Self, a: TypeId, b: TypeId| checker.assignable(a, b) || checker.assignable(b, a);
        let returns = o.ret == well_known::VOID || related(self, o.ret, i.ret);
        // The implementation may ignore parameters the overload has, not ask for more than it passes.
        let arity = i.min_args() <= o.params.len() || o.params.iter().any(|p| p.rest);
        let params = arity && o.params.iter().zip(&i.params).all(|(a, b)| related(self, a.ty, b.ty));
        if !returns || !params {
            let message = "This overload signature is not compatible with its implementation signature.";
            self.report_official(2394, overload.ident.span, message.to_owned());
        }
    }

    /// The signature of a function from its annotations.
    pub(crate) fn first_call(&mut self, function: &Function) -> Signature {
        let type_params = self.type_param_list(function.type_params.as_deref());
        self.with_type_params(function.type_params.as_deref(), |c| {
            let params: Vec<Parameter> = function.params.iter().map(|param| c.parameter(&param.pat, None)).collect();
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
        let frames = self.narrowing.len();
        let names = assigned_names(stmts.iter());
        self.declared.auto_lets.assigned_names.push(names.clone());
        self.declared.block_assignments.push(crate::flow::last_assignments(stmts));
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
        // What the block assigns keeps the type it was narrowed to after the block, unlike what its conditions tell.
        self.declared.auto_lets.assigned_names.pop();
        self.declared.block_assignments.pop();
        let kept: Vec<(usize, TypeId)> = self
            .assigned_symbols(&names)
            .into_iter()
            .filter_map(|index| self.narrowed(index).map(|ty| (index, ty)))
            .collect();
        self.pop_scope();
        self.narrowing.truncate(frames);
        for (index, ty) in kept {
            self.narrow_to(index, ty);
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Decl(decl) => self.check_decl(decl),
            Stmt::Expr(expr) => {
                // A `yield` whose value is dropped needs no type for it.
                if let rtc_swc::ast::Expr::Yield(value) = expr.expr.as_ref() {
                    self.yield_expr(value, true);
                    self.ir.expression(self.file, &expr.expr, well_known::ERROR);
                } else {
                    self.check_expr(&expr.expr, None);
                    self.apply_assertion(&expr.expr);
                }
            }
            Stmt::Block(block) => self.check_block(&block.stmts),
            Stmt::Return(ret) => self.check_return(ret.span, ret.arg.as_deref()),
            Stmt::If(branch) => self.check_if(branch),
            Stmt::While(looping) => {
                self.widen_loop_assignments(&looping.body);
                self.check_condition(&looping.test);
                let (yes, no) = (self.facts(&looping.test, true), self.facts(&looping.test, false));
                self.push_facts(yes);
                let joined = self.check_loop(&looping.body, is_true(&looping.test), false);
                self.pop_facts();
                self.push_facts(joined);
                // The loop ends when its test is false: that holds after it, until the block ends.
                self.push_facts(no);
            }
            Stmt::Switch(switch) => self.check_switch(switch),
            Stmt::For(looping) => self.check_for(looping),
            Stmt::DoWhile(looping) => {
                self.widen_loop_assignments(&looping.body);
                // The body runs at least once, so what it assigns is assigned after the loop.
                let joined = self.check_loop(&looping.body, false, true);
                self.check_condition(&looping.test);
                self.push_facts(joined);
            }
            Stmt::Break(brk) => {
                // An unlabelled `break` leaves the innermost loop or switch; a labelled one, the statement so labelled.
                let label = brk.label.as_ref().map(|l| l.sym.to_string());
                let state = self.assigned_state();
                if let Some(frame) = self.breaks.iter_mut().rev().find(|(own, _)| *own == label) {
                    frame.1.push(state);
                }
            }
            Stmt::ForIn(looping) => self.check_for_in(looping),
            Stmt::Labeled(labeled) => self.check_labelled(labeled),
            Stmt::Throw(throw) => {
                self.check_expr(&throw.arg, None);
            }
            Stmt::Try(attempt) => self.check_try(attempt),
            Stmt::ForOf(looping) => self.check_for_of(looping),
            _ => {}
        }
    }

    /// An `if`: each branch under what its test tells, merged definite assignment, and when one branch always
    /// leaves, what the other branch's condition tells holds after the `if`, until the block ends.
    fn check_if(&mut self, branch: &rtc_swc::ast::IfStmt) {
        self.check_condition(&branch.test);
        self.check_known_truthy(&branch.test, &[Guarded::Stmt(&branch.cons)]);
        if let Stmt::Empty(empty) = branch.cons.as_ref() {
            let message = "The body of an 'if' statement cannot be the empty statement.".to_owned();
            self.report_official(1313, empty.span, message);
        }
        let (yes, no) = (self.facts(&branch.test, true), self.facts(&branch.test, false));
        let tracked = self.if_tracked(branch, &yes, &no);
        let frames = self.narrowing.len();
        let before = self.assigned_state();
        self.push_facts(yes);
        self.check_stmt(&branch.cons);
        let then_types = self.types_of(&tracked);
        self.narrowing.truncate(frames);
        let then = self.assigned_state();
        self.restore_assigned(&before);
        self.push_facts(no);
        if let Some(alt) = &branch.alt {
            self.check_stmt(alt);
        }
        let else_types = self.types_of(&tracked);
        self.narrowing.truncate(frames);
        let otherwise = self.assigned_state();
        // A branch that never reaches the code after the `if` takes no part in what holds there.
        let then_reaches = !ends_abruptly(&branch.cons);
        let else_reaches = !branch.alt.as_deref().is_some_and(ends_abruptly);
        let merged: Vec<bool> = match (then_reaches, else_reaches) {
            (false, true) => otherwise,
            (true, false) => then,
            _ => then.iter().zip(&otherwise).map(|(a, b)| *a && *b).collect(),
        };
        self.restore_assigned(&merged);
        let mut joined = Vec::new();
        for (k, &(symbol, assigned)) in tracked.iter().enumerate() {
            let ty = match (then_reaches, else_reaches) {
                (true, false) => then_types[k],
                (false, true) => else_types[k],
                (true, true) if assigned => self.types.union(&[then_types[k], else_types[k]]),
                _ => continue,
            };
            joined.push((symbol, ty));
        }
        if !joined.is_empty() {
            self.push_facts(joined);
        }
    }

    /// The names whose type after an `if` may differ from before it: those its test narrows, and those its branches
    /// assign (marked `true`).
    fn if_tracked(&self, branch: &rtc_swc::ast::IfStmt, yes: &[Fact], no: &[Fact]) -> Vec<(usize, bool)> {
        let mut names = Vec::new();
        crate::flow::assigned_in(&branch.cons, &mut names);
        if let Some(alt) = &branch.alt {
            crate::flow::assigned_in(alt, &mut names);
        }
        let mut tracked: Vec<(usize, bool)> = self.assigned_symbols(&names).into_iter().map(|s| (s, true)).collect();
        for (symbol, _) in yes.iter().chain(no) {
            if !tracked.iter().any(|(s, _)| s == symbol) {
                tracked.push((*symbol, false));
            }
        }
        tracked.sort_unstable();
        tracked.dedup_by_key(|(s, _)| *s);
        tracked
    }

    /// The type each tracked name has here: its narrowed type, or its declared one.
    fn types_of(&mut self, tracked: &[(usize, bool)]) -> Vec<TypeId> {
        tracked.iter().map(|&(symbol, _)| self.type_here(symbol)).collect()
    }

    /// A `switch`: its clauses share one scope, as in the official compiler.
    fn check_switch(&mut self, switch: &rtc_swc::ast::SwitchStmt) {
        let discriminant = self.check_expr(&switch.discriminant, None);
        // A `break` in a switch leaves the switch, not a loop around it.
        self.breaks.push((None, Vec::new()));
        let frames = self.narrowing.len();
        self.push_scope();
        self.hoist_stmts(switch.cases.iter().flat_map(|case| &case.cons));
        let before = self.assigned_state();
        let mut falling: Option<Vec<bool>> = None;
        let last = switch.cases.len().saturating_sub(1);
        let values = self.case_values(switch, discriminant);
        let all_values: Vec<TypeId> = values.iter().flatten().copied().collect();
        // The values of the clauses that fall into the current one, which narrow it together.
        let mut group: Vec<TypeId> = Vec::new();
        for (i, case) in switch.cases.iter().enumerate() {
            // A clause starts from the switch's start, or also from the end of the clause that falls into it.
            self.check_using_in_case(case);
            let start = falling.take().map_or_else(|| before.clone(), |end| both(&before, &end));
            self.restore_assigned(&start);
            group.extend(values[i]);
            let facts = if case.test.is_none() {
                self.switch_facts(&switch.discriminant, &all_values, true)
            } else {
                self.switch_facts(&switch.discriminant, &group, false)
            };
            let clause_frames = self.narrowing.len();
            self.push_facts(facts);
            for stmt in &case.cons {
                self.check_stmt(stmt);
            }
            self.narrowing.truncate(clause_frames);
            if !case.cons.is_empty() {
                group.clear();
            }
            if !case.cons.iter().any(ends_abruptly) {
                if i < last && !case.cons.is_empty() {
                    self.report(codes::FALLTHROUGH, case.span, "Fallthrough case in switch.".to_owned());
                }
                falling = Some(self.assigned_state());
            }
        }
        // After the switch: each `break`, the end of the last clause, and the start when no clause is `default`.
        let mut exits = self.breaks.pop().map(|(_, states)| states).unwrap_or_default();
        exits.extend(falling);
        if !switch.cases.iter().any(|case| case.test.is_none()) {
            exits.push(before.clone());
        }
        let merged = exits
            .iter()
            .fold(None, |acc: Option<Vec<bool>>, exit| Some(acc.map_or_else(|| exit.clone(), |acc| both(&acc, exit))));
        self.restore_assigned(&merged.unwrap_or(before));
        self.pop_scope();
        self.narrowing.truncate(frames);
    }

    /// A classic `for`: its declarations in their own scope, then the test, the update and the body, which may not
    /// run.
    fn check_for(&mut self, looping: &rtc_swc::ast::ForStmt) {
        let frames = self.narrowing.len();
        self.push_scope();
        match &looping.init {
            Some(rtc_swc::ast::VarDeclOrExpr::VarDecl(var)) => {
                self.hoist_decl(&Decl::Var(var.clone()));
                self.check_var(var);
            }
            Some(rtc_swc::ast::VarDeclOrExpr::Expr(expr)) => {
                self.check_expr(expr, None);
            }
            None => {}
        }
        self.widen_loop_assignments(&looping.body);
        if let Some(test) = &looping.test {
            self.check_condition(test);
            let facts = self.facts(test, true);
            self.push_facts(facts);
        }
        let endless = looping.test.as_deref().is_none_or(is_true);
        let joined = self.check_loop(&looping.body, endless, false);
        if let Some(update) = &looping.update {
            self.check_expr(update, None);
        }
        self.pop_scope();
        self.narrowing.truncate(frames);
        self.push_facts(joined);
    }

    /// `try`, `catch` with its binding typed `unknown` (`useUnknownInCatchVariables`), and `finally`.
    /// A labelled statement: after it, what holds where its body ends merged with each `break` to its label.
    fn check_labelled(&mut self, labeled: &rtc_swc::ast::LabeledStmt) {
        self.breaks.push((Some(labeled.label.sym.to_string()), Vec::new()));
        self.check_stmt(&labeled.body);
        let breaks = self.breaks.pop().map(|(_, states)| states).unwrap_or_default();
        let merged = breaks.iter().fold(self.assigned_state(), |acc, state| both(&acc, state));
        self.restore_assigned(&merged);
    }

    /// The type of each clause's value, checked against the discriminant's type (`None` for `default`).
    fn case_values(&mut self, switch: &rtc_swc::ast::SwitchStmt, discriminant: TypeId) -> Vec<Option<TypeId>> {
        switch
            .cases
            .iter()
            .map(|case| {
                case.test.as_ref().map(|test| {
                    let value = self.check_expr(test, None);
                    self.check_case_value(discriminant, value, test.span());
                    value
                })
            })
            .collect()
    }

    /// A `case` value the `switch` value can never equal, as an equality compares them (TS2678).
    fn check_case_value(&mut self, discriminant: TypeId, value: TypeId, span: Span) {
        if self.comparable(discriminant, value) {
            return;
        }
        let (a, b) = (self.types.display(value), self.types.display(discriminant));
        self.report_numbered(codes::COMPARISON, 2678, span, format!("Type '{a}' is not comparable to type '{b}'."));
    }

    /// A `try`: the `catch` may start before anything the `try` assigns, so what is assigned after them is what both
    /// assign, or what the one that reaches the end assigns; the `finally` adds what it assigns.
    fn check_try(&mut self, attempt: &rtc_swc::ast::TryStmt) {
        let before = self.assigned_state();
        self.check_block(&attempt.block.stmts);
        let after_try = self.assigned_state();
        if let Some(handler) = &attempt.handler {
            self.restore_assigned(&before);
            self.push_scope();
            if let Some(Pat::Ident(binding)) = &handler.param {
                let ty = binding.type_ann.as_ref().map_or(well_known::UNKNOWN, |t| self.resolve(&t.type_ann));
                // What is thrown has no known type: an annotation may only say so (TS1196).
                let open = |a: &TsTypeAnn| {
                    matches!(a.type_ann.as_ref(), rtc_swc::ast::TsType::TsKeywordType(k)
                        if matches!(k.kind, rtc_swc::ast::TsKeywordTypeKind::TsAnyKeyword | rtc_swc::ast::TsKeywordTypeKind::TsUnknownKeyword))
                };
                if let Some(annotation) = binding.type_ann.as_deref().filter(|a| !open(a)) {
                    let message = "Catch clause variable type annotation must be 'any' or 'unknown' if specified.";
                    self.report_official(1196, annotation.type_ann.span(), message.to_owned());
                }
                let index = self.declare(&binding.id.sym, ty, SymbolKind::Let, binding.id.span);
                self.symbols[index].reached = true;
                self.mark_assigned(index);
                if assigned_names(handler.body.stmts.iter()).iter().any(|n| *n == *binding.id.sym) {
                    self.declared.reassigned.insert(index);
                }
                if let Some(at) = crate::flow::last_assignments(&handler.body.stmts).get(&*binding.id.sym) {
                    self.declared.last_assigned.insert(index, *at);
                }
            } else if let Some(pattern) = &handler.param {
                // A destructured binding reads what is thrown, of unknown type.
                self.bind_pattern(pattern, well_known::UNKNOWN, Binding::New(SymbolKind::Let));
            }
            self.check_catch_redeclarations(handler);
            self.check_block(&handler.body.stmts);
            self.pop_scope();
            let after_catch = self.assigned_state();
            let try_reaches = !attempt.block.stmts.iter().any(ends_abruptly);
            let catch_reaches = !handler.body.stmts.iter().any(ends_abruptly);
            let merged: Vec<bool> = match (try_reaches, catch_reaches) {
                (true, false) => after_try,
                (false, true) => after_catch,
                _ => after_try.iter().zip(&after_catch).map(|(a, b)| *a && *b).collect(),
            };
            self.restore_assigned(&merged);
        }
        if let Some(finalizer) = &attempt.finalizer {
            let merged = self.assigned_state();
            self.restore_assigned(&before);
            self.check_block(&finalizer.stmts);
            let after_finally = self.assigned_state();
            let joined: Vec<bool> = merged.iter().zip(&after_finally).map(|(a, b)| *a || *b).collect();
            self.restore_assigned(&joined);
        }
    }

    fn check_for_in(&mut self, looping: &rtc_swc::ast::ForInStmt) {
        if let ForHead::UsingDecl(using) = &looping.left {
            self.check_using_in_for_in(using);
        }
        let object = self.check_loop_source(&looping.left, &looping.right);
        self.widen_loop_assignments(&looping.body);
        let before = self.assigned_state();
        self.push_scope();
        // The names of a type parameter's properties are its keys that are strings.
        let name = if matches!(self.types.get(object), Type::Param(_)) {
            let keys = self.keyof(object);
            self.types.intersect(&[keys, well_known::STRING])
        } else {
            well_known::STRING
        };
        match &looping.left {
            ForHead::VarDecl(var) => self.bind_loop_variable(var, name),
            // What an object of an unknown type names is unknown too.
            head @ ForHead::Pat(_) if object == well_known::ERROR => self.assign_loop_head(head, object),
            head @ ForHead::Pat(_) => self.assign_loop_head(head, name),
            ForHead::UsingDecl(_) => {}
        }
        let joined = self.check_loop_body(&looping.body);
        self.pop_scope();
        self.push_facts(joined);
        // The loop may never run: what its head assigns is not assigned after it.
        self.restore_assigned(&before);
    }

    /// A `for…of`: its variable takes the element type of what it iterates, and TS2488 when that is not iterable.
    fn check_for_of(&mut self, looping: &rtc_swc::ast::ForOfStmt) {
        // A `using` head binds its name as a `const` one does.
        let head = match &looping.left {
            ForHead::UsingDecl(using) => ForHead::VarDecl(Box::new(crate::using::as_const(using))),
            other => other.clone(),
        };
        let iterated = self.check_loop_source(&head, &looping.right);
        let iterated = self.known(&looping.right, iterated);
        self.widen_loop_assignments(&looping.body);
        self.check_iterated(iterated, looping.right.span(), looping.is_await);
        let element = self.element_of(iterated);
        let before = self.assigned_state();
        self.push_scope();
        match &looping.left {
            ForHead::VarDecl(var) => self.bind_loop_variable(var, element),
            // An existing name or member the loop assigns.
            head @ ForHead::Pat(_) => self.assign_loop_head(head, element),
            ForHead::UsingDecl(using) => self.bind_loop_variable(&crate::using::as_const(using), element),
        }
        let joined = self.check_loop_body(&looping.body);
        self.pop_scope();
        self.push_facts(joined);
        self.restore_assigned(&before);
    }

    /// Checks the body of a loop, which may not run: what it assigns is not definitely assigned after it.
    fn check_loop_body(&mut self, body: &Stmt) -> Vec<Fact> {
        self.check_loop(body, false, false)
    }

    /// Checks the body of a loop and sets the definite assignment after it: where its test is false (`endless`
    /// loops have none) — the state before the body, or after it for a `do…while` (`runs_once`) — merged with the
    /// state at each `break` of the loop.
    fn check_loop(&mut self, body: &Stmt, endless: bool, runs_once: bool) -> Vec<Fact> {
        let before = self.assigned_state();
        self.breaks.push((None, Vec::new()));
        self.check_stmt(body);
        let joined = self.join_loop_assignments();
        let breaks = self.breaks.pop().map(|(_, states)| states).unwrap_or_default();
        let after = self.assigned_state();
        let mut exits: Vec<Vec<bool>> = breaks;
        if !endless {
            exits.push(if runs_once { after.clone() } else { before.clone() });
        }
        let merged: Vec<bool> = (0..after.len())
            .map(|i| {
                if i >= before.len() {
                    return after[i];
                }
                exits.iter().all(|state| state.get(i).copied().unwrap_or(true))
            })
            .collect();
        self.restore_assigned(&merged);
        joined
    }

    fn bind_loop_variable(&mut self, var: &VarDecl, element: TypeId) {
        let kind = if var.kind == VarDeclKind::Const { SymbolKind::Const } else { SymbolKind::Let };
        for declarator in &var.decls {
            if let Pat::Ident(binding) = &declarator.name {
                let index = self.declare(&binding.id.sym, element, kind, binding.id.span);
                self.symbols[index].reached = true;
                self.mark_assigned(index);
            } else {
                // A pattern binds each of its names from the element (TS2451 for a name it repeats).
                self.bind_pattern(&declarator.name, element, Binding::New(kind));
            }
        }
    }

    /// The value a `for…of` or `for…in` loop goes over, checked where the names a `let` or `const` head declares
    /// exist but are not yet reached: reading one there is TS2448, and TS7022 at the name it reads itself through.
    fn check_loop_source(&mut self, head: &ForHead, source: &rtc_swc::ast::Expr) -> TypeId {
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
                let message = format!(
                    "'{name}' implicitly has type 'any' because it does not have a type annotation and is referenced directly or indirectly in its own initializer."
                );
                self.report_numbered(codes::IMPLICIT_ANY, 7022, span, message);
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
            Type::String | Type::StringLiteral(_) => well_known::STRING,
            Type::Union(members) => {
                let elements: Vec<TypeId> = members.iter().map(|m| self.element_of(*m)).collect();
                self.types.union(&elements)
            }
            Type::Intersection(members) => match self.types.constrained(&members) {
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
            return Some(param.clone());
        }
        let rest_index = context.params.iter().position(|p| p.rest).filter(|r| *r <= index)?;
        let rest = &context.params[rest_index];
        let expanded = self.types.expand(rest.ty);
        let ty = match self.types.get(expanded).clone() {
            Type::Tuple { elements, .. } => elements.get(index - rest_index).copied().unwrap_or(well_known::UNDEFINED),
            _ => self.element_of(rest.ty),
        };
        Some(Parameter { ty, optional: true, rest: false, ..rest.clone() })
    }

    /// The type the signature `context` gives a rest parameter at `index`: its own rest parameter there, or a tuple of
    /// the parameters left.
    fn rest_context(&mut self, context: &Signature, index: usize) -> TypeId {
        let left = context.params.get(index..).unwrap_or_default();
        if let [only] = left
            && only.rest
        {
            return only.ty;
        }
        if left.iter().any(|p| p.rest) {
            let elements: Vec<TypeId> =
                left.to_vec().iter().map(|p| if p.rest { self.element_of(p.ty) } else { p.ty }).collect();
            let element = self.types.union(&elements);
            return self.types.intern(Type::Array { element, readonly: false });
        }
        self.types.intern(Type::Tuple { elements: left.iter().map(|p| p.ty).collect(), readonly: false })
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
            if self.symbols[index].assigned != *assigned {
                self.symbols[index].assigned = *assigned;
                self.sync_narrowing(index);
            }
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
        if let Some(index) = self.lookup(&function.ident.sym)
            && !self.overloaded.contains(&index)
        {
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
                let named = function.ident.as_ref().and_then(|ident| self.lookup_local(&ident.sym));
                let default = self.modules.get(self.file).and_then(|m| m.exports.get("default")).cloned();
                let unnamed = match default {
                    Some(crate::modules::Export::Local { value: Some(symbol), .. }) => Some(symbol),
                    _ => None,
                };
                if let Some(symbol) = named.or(unnamed) {
                    self.symbols[symbol].ty = self.with_expandos(symbol, ty);
                }
            }
            DefaultDecl::TsInterfaceDecl(_) => {}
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
            let context = this.map_or(crate::binder::ThisContext::Implicit, crate::binder::ThisContext::Typed);
            c.push_this(context);
            let body = f.body.as_ref().map(|b| b.stmts.as_slice());
            c.function_kind =
                crate::lib_types::FunctionKind { is_async: f.is_async, is_generator: f.is_generator, is_expression };
            let ty = c.check_function(&f.params, body, f.return_type.as_deref(), contextual);
            c.pop_this();
            c.with_receiver(ty, this)
        })
    }

    /// A declarator that destructures: its value fits its annotation, or gives the names their types.
    fn check_var_pattern(&mut self, kind: VarDeclKind, declarator: &rtc_swc::ast::VarDeclarator) {
        let declared = pattern_annotation(&declarator.name).map(|t| self.resolve(&t.type_ann));
        let ty = match (&declarator.init, declared) {
            (Some(init), Some(target)) => {
                self.check_against(init, target, declarator.name.span(), false);
                target
            }
            (Some(init), None) => self.destructured_init(&declarator.name, init),
            (None, Some(target)) => target,
            (None, None) => well_known::ERROR,
        };
        if declared.is_some() {
            self.bind_annotated_pattern(&declarator.name, ty, Binding::Hoisted);
        } else {
            self.bind_pattern(&declarator.name, ty, Binding::Hoisted);
        }
        self.record_destructured_aliases(kind, declarator);
        if let (VarDeclKind::Const, Pat::Object(pattern)) = (kind, &declarator.name) {
            self.record_destructured_group(pattern, ty);
        }
    }

    /// `let x;` with neither a type nor a value: its type comes from what its body assigns to it.
    fn record_auto_let(&mut self, declarator: &rtc_swc::ast::VarDeclarator, name: &str, index: usize) {
        if declarator.init.is_some() || declarator.definite {
            return;
        }
        let assigned =
            self.declared.auto_lets.assigned_names.last().is_some_and(|names| names.iter().any(|n| n == name));
        self.declared.auto_lets.typed.insert(index, assigned);
    }

    /// The body of a function, a constructor or a static block, with the names it assigns anywhere known while it
    /// is checked (auto-typed `let`s and aliased conditions read them).
    pub(crate) fn check_body(&mut self, stmts: &[Stmt]) {
        let names = assigned_names(stmts.iter());
        let last = crate::flow::last_assignments(stmts);
        // A parameter the body assigns again holds no condition an alias tested, nor, after its last assignment,
        // a narrowing in the functions inside it.
        for name in &names {
            if let Some(index) = self.lookup_local(name)
                && self.symbols[index].kind == SymbolKind::Parameter
            {
                self.declared.reassigned.insert(index);
                if let Some(at) = last.get(name) {
                    self.declared.last_assigned.insert(index, *at);
                }
            }
        }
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
                self.report_own_reads(names);
                continue;
            };
            let declared = binding.type_ann.as_ref().map(|t| self.resolve(&t.type_ann));
            let mut given = None;
            let ty = match (declared, &declarator.init) {
                (Some(target), Some(init)) => {
                    let symbol = self.lookup(&binding.id.sym);
                    let at = binding.id.span;
                    if !symbol.is_some_and(|symbol| self.check_annotated_expando(symbol, init, target, at)) {
                        given = Some(self.check_against(init, target, at, false));
                    }
                    target
                }
                (Some(target), None) => target,
                (None, Some(init)) => {
                    self.name_class_value(&binding.id.sym, init);
                    self.name_function(&binding.id.sym, binding.id.span, init);
                    let ty = self.check_expr(init, None);
                    if var.kind == VarDeclKind::Const { ty } else { self.widen_value(init, ty) }
                }
                (None, None) => well_known::ERROR,
            };
            self.report_own_reads(names);
            if let Some(index) = self.lookup(&binding.id.sym) {
                let body = declarator.init.as_deref().map_or(&[][..], crate::late_returns::body_of);
                self.check_function_cycle(index, &binding.id, body);
                let ty = self.settled(&crate::late_returns::Inferred::Function(index), ty, true);
                let empty = declared.is_none() && self.begins_empty(&binding.id, declarator.init.as_deref());
                let ty = if empty { self.follow_elements(index) } else { ty };
                if var.kind == VarDeclKind::Let && declared.is_none() {
                    self.record_auto_let(declarator, &binding.id.sym, index);
                }
                self.record_reassigned(var.kind, &binding.id.sym, index);
                self.record_alias(var.kind, declarator, index);
                let ty = if declared.is_none() { self.with_expandos(index, ty) } else { ty };
                let symbol = &mut self.symbols[index];
                symbol.ty = ty;
                symbol.reached = true;
                // A definite assignment assertion (`let x!: T`) counts as an assignment.
                if declarator.init.is_some() || declared.is_none() || declarator.definite {
                    self.mark_assigned(index);
                }
                self.narrow_initialized(given, index);
            }
        }
    }

    /// A variable declared with a union type starts as the members of it that `value`, its initializer's, fits.
    fn narrow_initialized(&mut self, value: Option<TypeId>, index: usize) {
        let is_union = matches!(self.types.get(self.symbols[index].ty), Type::Union(_));
        if let Some(value) = value.filter(|v| *v != well_known::ERROR && is_union) {
            self.narrow_assigned(index, value);
        }
    }

    /// Keeps whether the variable `name` is assigned again after its declaration, and where last.
    fn record_reassigned(&mut self, kind: VarDeclKind, name: &str, index: usize) {
        let names = self.declared.auto_lets.assigned_names.last();
        if kind != VarDeclKind::Const && names.is_some_and(|names| names.iter().any(|n| *n == *name)) {
            self.declared.reassigned.insert(index);
        }
        let last = self.declared.block_assignments.last().and_then(|block| block.get(name));
        if let (VarDeclKind::Let, Some(at)) = (kind, last.copied()) {
            self.declared.last_assigned.insert(index, at);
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
        self.opened_by_pattern(pattern, init, ty)
    }

    /// The type of an initializer as the shape of its pattern asks: a tuple for an array literal under an array
    /// pattern, also inside the literal's own parts.
    fn pattern_literal(&mut self, pattern: &Pat, init: &rtc_swc::ast::Expr) -> TypeId {
        let pattern = match pattern {
            Pat::Assign(assign) => assign.left.as_ref(),
            other => other,
        };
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
        let tuple = self.types.intern(Type::Tuple { elements, readonly: false });
        self.ir.expression(self.file, init, tuple);
        tuple
    }

    /// The body of an arrow that is an expression: against the declared return type, or the type it returns.
    fn expression_body(
        &mut self,
        expr: &rtc_swc::ast::Expr,
        declared: Option<TypeId>,
        contextual: Option<&Signature>,
        kind: crate::lib_types::FunctionKind,
    ) -> TypeId {
        if let Some(target) = declared {
            let target = self.return_target(kind, target);
            self.check_returned(expr, target, expr.span(), kind);
            return target;
        }
        let ty = self.check_returning(|c| c.check_expr(expr, contextual.map(|c| c.ret)));
        self.refine_parameter(expr, ty);
        let ty = if kind.is_async { self.awaited(ty) } else { ty };
        self.widen_value(expr, ty)
    }

    /// A returned value against what the function must return: in an `async` function, a promise of it fits too. Each
    /// branch of a conditional is a returned value of its own.
    fn check_returned(
        &mut self,
        arg: &rtc_swc::ast::Expr,
        target: TypeId,
        at: Span,
        kind: crate::lib_types::FunctionKind,
    ) -> TypeId {
        let bare = crate::flow::unparenthesized(arg);
        if let rtc_swc::ast::Expr::Cond(cond) = bare {
            let ty = self.each_branch(cond, |c, branch| c.check_returned(branch, target, branch.span(), kind));
            self.ir.expression(self.file, arg, ty);
            self.ir.expression(self.file, bare, ty);
            return ty;
        }
        // A literal is no promise: what does not fit is reported inside it, as in any other function.
        let literal = matches!(bare, rtc_swc::ast::Expr::Object(_) | rtc_swc::ast::Expr::Array(_));
        if literal || !kind.is_async {
            return self.check_against(arg, target, at, false);
        }
        let ty = self.check_expr(arg, Some(target));
        let awaited = self.awaited_at(ty, at, crate::thenables::Awaiting::Returned);
        if !self.assignable(awaited, target) {
            let message = self.not_assignable(awaited, target, false);
            self.report(codes::NOT_ASSIGNABLE, at, message);
        }
        ty
    }

    /// A value a constructor returns must fit the instance type of its class: TS2322 and TS2409 at the `return`
    /// otherwise.
    fn check_constructor_return(&mut self, arg: &rtc_swc::ast::Expr, instance: TypeId, at: Span) {
        let ty = self.check_expr(arg, Some(instance));
        if self.assignable(ty, instance) {
            return;
        }
        let message = self.not_assignable(ty, instance, false);
        self.report(codes::NOT_ASSIGNABLE, at, message);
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
            self.check_returned(arg, target, keyword, kind);
            target
        } else {
            let ty = self.check_returning(|c| c.check_expr(arg, None));
            if is_only {
                self.refine_parameter(arg, ty);
            }
            let ty = if kind.is_async { self.awaited(ty) } else { ty };
            self.widen_value(arg, ty)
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
        let ty = self.check_callable_body(params, body, return_type, contextual);
        self.uninitialized_fields = fields;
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

    /// Checks the body of a function, whose narrowings end with it; gives back `context` with what it returns.
    pub(crate) fn in_function(&mut self, context: ReturnContext, check: impl FnOnce(&mut Self)) -> ReturnContext {
        self.returns.push(context);
        let frames = self.narrowing.len();
        self.push_facts(Vec::new());
        check(self);
        self.narrowing.truncate(frames);
        self.returns.pop().expect("the function's return context")
    }

    /// The function type of `signature`.
    fn callable(&mut self, signature: Signature) -> TypeId {
        self.types.intern(Type::Object { properties: Vec::new(), calls: vec![signature] })
    }

    fn check_callable_body(
        &mut self,
        params: &[&Pat],
        body: Option<Body<'_>>,
        return_type: Option<&TsTypeAnn>,
        contextual: Option<&Signature>,
    ) -> TypeId {
        let kind = std::mem::take(&mut self.function_kind);
        let immediate = std::mem::take(&mut self.declared.immediate);
        self.check_optional_patterns(params, body.is_some());
        self.push_scope();
        let signature_params = self.bind_params(params, contextual);
        let declared = return_type.map(|t| self.resolve(&t.type_ann)).or_else(|| self.declared.getter_return.take());
        let predicate = self.predicate(return_type, &signature_params);
        if let (Some(annotation), Some(target)) = (return_type, declared) {
            self.check_result_annotation(kind, annotation, target, body.is_some());
        }
        let context = ReturnContext {
            declared,
            returned: Vec::new(),
            scope: self.scopes.len(),
            kind,
            yielded: Vec::new(),
            immediate,
            start: body_start(body),
            has_return: false,
            returning: false,
            frames: self.narrowing.len(),
            instance: None,
            parameters: params.iter().map(|pat| self.named_parameter(pat)).collect(),
            refined: None,
        };
        let mut expression_type = None;
        let context = self.in_function(context, |c| match body {
            Some(Body::Block(stmts)) => c.check_body(stmts),
            Some(Body::Expr(expr)) => expression_type = Some(c.expression_body(expr, declared, contextual, kind)),
            None => {}
        });
        self.pop_scope();
        if let (Some(Body::Block(stmts)), Some(annotation), Some(target)) = (body, return_type, declared) {
            let target = self.return_target(kind, target);
            if !kind.is_generator {
                self.check_all_paths_return(stmts, annotation, target);
            }
        }
        let ret = match (declared, expression_type) {
            (Some(target), _) => target,
            (None, Some(ty)) => self.inferred_return(kind, ty, well_known::NEVER),
            (None, None) => self.block_return(body, &context),
        };
        let ret = if declared.is_none() { self.declared.recursive_returns.named_result(ret) } else { ret };
        let predicate = predicate.or(context.refined.filter(|_| ret == well_known::BOOLEAN));
        self.callable(Signature { predicate, ..Signature::new(signature_params, ret) })
    }

    /// The return type a block body without an annotation gives its function: the union of what it returns, `void`
    /// without a value, and `never` for a function expression with no `return` whose end is never reached.
    fn block_return(&mut self, body: Option<Body<'_>>, context: &ReturnContext) -> TypeId {
        let kind = context.kind;
        let unreachable_end = matches!(body, Some(Body::Block(stmts)) if stmts.iter().any(always_leaves));
        let never = kind.is_expression && unreachable_end && !context.has_return;
        let nothing = if never { well_known::NEVER } else { well_known::VOID };
        // A function that returns values and whose end may be reached also returns `undefined` there.
        let mut returned = context.returned.clone();
        if !returned.is_empty() && !unreachable_end && !kind.is_generator {
            returned.push(well_known::UNDEFINED);
        }
        let returned = if returned.is_empty() { nothing } else { self.types.union(&returned) };
        let yielded = self.types.union(&context.yielded);
        self.inferred_return(kind, returned, yielded)
    }

    /// Declares the parameters of a function in its scope and returns them for its signature.
    pub(crate) fn bind_params(&mut self, params: &[&Pat], contextual: Option<&Signature>) -> Vec<Parameter> {
        let mut signature_params = Vec::new();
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
                Pat::Assign(assign) => param.ty = self.parameter_default(assign, param.ty, context.is_some()),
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
            self.bind_param(pat, bound, context.is_some());
            if let Pat::Object(pattern) = pat {
                self.record_destructured_group(pattern, param.ty);
            }
            signature_params.push(param);
        }
        signature_params
    }

    /// The type of a parameter with a default: the default fits the annotation or the type the context gives, or gives
    /// the parameter its own type, widened.
    fn parameter_default(&mut self, assign: &rtc_swc::ast::AssignPat, ty: TypeId, has_context: bool) -> TypeId {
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
            self.check_against(&assign.right, ty, assign.right.span(), false);
            return ty;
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
    fn check_all_paths_return(&mut self, stmts: &[Stmt], annotation: &TsTypeAnn, target: TypeId) {
        let takes_undefined =
            matches!(self.types.get(target), Type::Void | Type::Undefined | Type::Unknown | Type::Error | Type::Never)
                || self.types.members(target).contains(&well_known::UNDEFINED);
        let exhaustive = |s: &Stmt| matches!(s, Stmt::Switch(switch) if self.exhaustive_switch(switch));
        if takes_undefined || stmts.iter().any(|s| always_leaves(s) || exhaustive(s)) {
            return;
        }
        // With no `return` of a value at all, the official compiler says so (TS2355); otherwise a path misses it.
        if stmts.iter().any(crate::class_check::returns_value) {
            let message = "Function lacks ending return statement and return type does not include 'undefined'.";
            self.report_numbered(codes::NOT_ALL_PATHS_RETURN, 2366, annotation.type_ann.span(), message.to_owned());
        } else {
            let message =
                "A function whose declared type is neither 'undefined', 'void', nor 'any' must return a value.";
            self.report_numbered(codes::NOT_ALL_PATHS_RETURN, 2355, annotation.type_ann.span(), message.to_owned());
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
fn annotated(pat: &Pat) -> bool {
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

/// Whether control never goes past `stmt`: it returns or throws on every path.
pub(crate) fn always_leaves(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(_) | Stmt::Throw(_) => true,
        Stmt::Block(block) => block.stmts.iter().any(always_leaves),
        Stmt::If(branch) => branch.alt.as_ref().is_some_and(|alt| always_leaves(&branch.cons) && always_leaves(alt)),
        Stmt::Labeled(labeled) => always_leaves(&labeled.body),
        Stmt::Try(attempt) => {
            let finally_leaves = attempt.finalizer.as_ref().is_some_and(|f| f.stmts.iter().any(always_leaves));
            let body_leaves = attempt.block.stmts.iter().any(always_leaves)
                && attempt.handler.as_ref().is_none_or(|h| h.body.stmts.iter().any(always_leaves));
            finally_leaves || body_leaves
        }
        Stmt::Switch(switch) => switch_leaves(switch),
        // An endless loop that nothing breaks out of never lets control past it.
        Stmt::While(l) => is_true(&l.test) && !breaks_out(&l.body),
        Stmt::DoWhile(l) => is_true(&l.test) && !breaks_out(&l.body),
        Stmt::For(l) => l.test.as_deref().is_none_or(is_true) && !breaks_out(&l.body),
        _ => false,
    }
}

/// Whether a `switch` never lets control past it: it has a `default`, no `break` of its own, and its last clause
/// leaves; earlier clauses either leave or fall through to the next.
fn switch_leaves(switch: &rtc_swc::ast::SwitchStmt) -> bool {
    let has_default = switch.cases.iter().any(|case| case.test.is_none());
    let breaks = switch.cases.iter().any(|case| case.cons.iter().any(breaks_out));
    let last_leaves = switch.cases.last().is_some_and(|case| case.cons.iter().any(always_leaves));
    has_default && !breaks && last_leaves
}

/// Whether `stmt` holds an unlabeled `break` that leaves the `switch` around it.
fn breaks_out(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Break(brk) => brk.label.is_none(),
        Stmt::Block(block) => block.stmts.iter().any(breaks_out),
        Stmt::If(branch) => breaks_out(&branch.cons) || branch.alt.as_deref().is_some_and(breaks_out),
        Stmt::Labeled(labeled) => breaks_out(&labeled.body),
        Stmt::Try(attempt) => {
            attempt.block.stmts.iter().any(breaks_out)
                || attempt.handler.as_ref().is_some_and(|h| h.body.stmts.iter().any(breaks_out))
                || attempt.finalizer.as_ref().is_some_and(|f| f.stmts.iter().any(breaks_out))
        }
        _ => false,
    }
}

/// Whether `test` is the literal `true`, which makes a loop endless.
fn is_true(test: &rtc_swc::ast::Expr) -> bool {
    matches!(test, rtc_swc::ast::Expr::Lit(rtc_swc::ast::Lit::Bool(b)) if b.value)
}

/// Whether control never reaches the statement after `stmt`: it returns, throws, breaks or continues on every path.
fn ends_abruptly(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(_) | Stmt::Throw(_) | Stmt::Break(_) | Stmt::Continue(_) => true,
        Stmt::Block(block) => block.stmts.iter().any(ends_abruptly),
        Stmt::If(branch) => branch.alt.as_deref().is_some_and(|alt| ends_abruptly(&branch.cons) && ends_abruptly(alt)),
        Stmt::Labeled(labeled) => ends_abruptly(&labeled.body),
        _ => false,
    }
}

/// What is assigned in both states.
fn both(a: &[bool], b: &[bool]) -> Vec<bool> {
    a.iter().zip(b).map(|(x, y)| *x && *y).collect()
}

/// A declaration of a list being hoisted.
#[derive(Clone, Copy)]
pub(crate) enum Hoisted<'a> {
    Decl(&'a Decl),
    Default(&'a DefaultDecl),
}

impl<'a> Hoisted<'a> {
    /// The type name it declares: a class's instance type (its members come with classes, T013), an interface or an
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
fn assigned_names<'a>(stmts: impl Iterator<Item = &'a Stmt>) -> Vec<String> {
    let mut names = Vec::new();
    for stmt in stmts {
        crate::flow::assigned_in(stmt, &mut names);
    }
    names
}
