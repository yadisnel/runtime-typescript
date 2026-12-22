//! Namespaces of declarations (007 T018, FR-001): a `namespace` block of a declaration file, such as the `JSX`
//! namespace of `rt:ui/jsx-runtime`, holds types that qualified names reach (`JSX.Element`). A program's own
//! namespaces are `strict::namespace`; their values are not modelled.

use std::collections::HashMap;

use rtc_swc::ast::{Decl, Ident, ModuleDecl, ModuleItem, Stmt, TsModuleDecl, TsModuleName, TsNamespaceBody};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

impl Checker {
    /// The namespace a declaration opens: its block's types hoisted in a scope of their own, which the namespace
    /// keeps; its index in the table of namespaces.
    pub(crate) fn namespace(&mut self, decl: &TsModuleDecl) -> Option<(String, usize)> {
        let TsModuleName::Ident(name) = &decl.id else { return None };
        let mut body = decl.body.as_ref()?;
        while let TsNamespaceBody::TsNamespaceDecl(inner) = body {
            body = &inner.body;
        }
        let TsNamespaceBody::TsModuleBlock(block) = body else { return None };
        self.push_scope();
        let items: Vec<crate::check_decl::Hoisted<'_>> = block
            .body
            .iter()
            .filter_map(|item| match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => Some(crate::check_decl::Hoisted::Decl(decl)),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => {
                    Some(crate::check_decl::Hoisted::Decl(&export.decl))
                }
                _ => None,
            })
            .collect();
        self.hoist_all(&items);
        let types = self.scope_types();
        self.pop_scope();
        let index = self.namespaces.len();
        self.namespaces.push(types);
        Some((name.sym.to_string(), index))
    }

    /// The type `namespace.member` names: a member of an enum, or a type a namespace exports; TS2503 for an unknown
    /// namespace, TS2694 for a member it does not have.
    pub(crate) fn qualified_type(&mut self, namespace: &Ident, member: &str, at: rtc_swc::common::Span) -> TypeId {
        let found = if let Some(members) = self.enum_members(&namespace.sym) {
            members.into_iter().find(|m| matches!(self.types.get(*m), Type::EnumMember { name, .. } if name == member))
        } else {
            let Some(index) = self.lookup_namespace(&namespace.sym) else {
                // The types of the library's own namespaces (`Intl.NumberFormat`) are not modelled.
                if crate::builtins::lib_value(&namespace.sym) && self.lookup(&namespace.sym).is_none() {
                    return well_known::ERROR;
                }
                // The object of a module in a cycle with this one is bound once every module is hoisted.
                let imported = |symbol: usize| self.is_imported_symbol(symbol) && self.symbols[symbol].alias.is_none();
                let declared = self.lookup_type_name(&namespace.sym);
                if declared == Some(well_known::ERROR) || self.lookup(&namespace.sym).is_some_and(imported) {
                    return well_known::ERROR;
                }
                if declared.is_some() {
                    let message =
                        format!("'{}' only refers to a type, but is being used as a namespace here.", namespace.sym);
                    self.report_official(2702, namespace.span, message);
                    return well_known::ERROR;
                }
                let message = format!("Cannot find namespace '{}'.", namespace.sym);
                self.report_official(2503, namespace.span, message);
                return well_known::ERROR;
            };
            self.namespaces[index].get(member).copied()
        };
        if let Some(ty) = found {
            return ty;
        }
        let message = format!("Namespace '{}' has no exported member '{member}'.", namespace.sym);
        self.report_official(2694, at, message);
        well_known::ERROR
    }

    /// Whether `namespace` is the object of a module that exports `member` as a value alone.
    fn is_value_of_module(&self, namespace: &str, member: &str) -> bool {
        let module = self.lookup_namespace(namespace).and_then(|index| self.declared.namespace_modules.get(&index));
        module
            .and_then(|module| self.exported(*module, member, 0))
            .is_some_and(|found| found.value.is_some() && found.ty.is_none())
    }

    /// The name a member of an enum gives as a key (`[Size.Small]`): what its value spells. It is asked while types
    /// are built, before any expression has its type.
    pub(crate) fn enum_key_name(&self, key: &rtc_swc::ast::Expr) -> Option<String> {
        let rtc_swc::ast::Expr::Member(member) = key else { return None };
        let (rtc_swc::ast::Expr::Ident(owner), rtc_swc::ast::MemberProp::Ident(name)) =
            (member.obj.as_ref(), &member.prop)
        else {
            return None;
        };
        let members = self.enum_members(&owner.sym)?;
        let named =
            |ty: &TypeId| matches!(self.types.get(*ty), Type::EnumMember { name: own, .. } if *own == *name.sym);
        self.literal_name(members.into_iter().find(named)?)
    }

    /// `namespace.Name<…>`: a type of a namespace, instantiated by its type arguments when the namespace is a module
    /// and the type is generic.
    pub(crate) fn qualified_reference(
        &mut self,
        namespace: &Ident,
        name: &rtc_swc::ast::TsQualifiedName,
        reference: &rtc_swc::ast::TsTypeRef,
    ) -> TypeId {
        if self.is_value_of_module(&namespace.sym, &name.right.sym) {
            let written = format!("{}.{}", namespace.sym, name.right.sym);
            let message = format!(
                "'{written}' refers to a value, but is being used as a type here. Did you mean 'typeof {written}'?"
            );
            let whole = rtc_swc::common::Span { hi: name.right.span.hi, ..namespace.span };
            self.report_official(2749, whole, message);
            return well_known::ERROR;
        }
        let ty = self.qualified_type(namespace, &name.right.sym, name.right.span);
        let module = self
            .lookup_namespace(&namespace.sym)
            .and_then(|index| self.declared.namespace_modules.get(&index))
            .copied();
        module.map_or(ty, |module| self.with_arguments(ty, module, &name.right, reference))
    }

    /// `ns.inner.Name<…>`: a type read through the objects of modules. A path through anything else is not modelled.
    pub(crate) fn nested_reference(
        &mut self,
        name: &rtc_swc::ast::TsQualifiedName,
        reference: &rtc_swc::ast::TsTypeRef,
    ) -> TypeId {
        let Some(module) = self.module_named(&name.left) else { return well_known::ERROR };
        let Some(found) = self.exported(module, &name.right.sym, 0) else {
            let message =
                format!("Namespace '\"{}\"' has no exported member '{}'.", self.modules[module].name, name.right.sym);
            self.report_official(2694, name.right.span, message);
            return well_known::ERROR;
        };
        found.ty.map_or(well_known::ERROR, |ty| self.with_arguments(ty, module, &name.right, reference))
    }

    /// The type `ty` that `module` exports as `name`, instantiated by the type arguments of `reference` when it is
    /// generic.
    fn with_arguments(
        &mut self,
        ty: TypeId,
        module: usize,
        name: &rtc_swc::ast::IdentName,
        reference: &rtc_swc::ast::TsTypeRef,
    ) -> TypeId {
        let Some(generic) = self.exported_generic(module, &name.sym) else { return ty };
        let written: Vec<&rtc_swc::ast::TsType> =
            reference.type_params.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let args: Vec<TypeId> = written.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<rtc_swc::common::Span> = written.iter().map(|a| rtc_swc::common::Spanned::span(*a)).collect();
        self.instantiate_generic(&name.sym, &generic, &args, &spans, reference.span)
    }

    /// The member types of the enum named `name`, when `name` is an enum.
    fn enum_members(&self, name: &str) -> Option<Vec<TypeId>> {
        let members = self.types.members(self.lookup_type_name(name)?);
        members.iter().all(|m| matches!(self.types.get(*m), Type::EnumMember { .. })).then_some(members)
    }

    /// The namespaces a module declares at its top level, exported or not.
    pub(crate) fn module_namespaces(&mut self, module: &rtc_swc::ast::Module) -> Vec<(String, usize, bool)> {
        let mut out = Vec::new();
        for item in &module.body {
            let (decl, exported) = match item {
                ModuleItem::Stmt(Stmt::Decl(Decl::TsModule(decl))) => (decl, false),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
                    Decl::TsModule(decl) => (decl, true),
                    _ => continue,
                },
                _ => continue,
            };
            if let Some((name, index)) = self.namespace(decl) {
                self.declare_namespace(&name, index);
                out.push((name, index, exported));
            }
        }
        out
    }
}

/// The table of namespaces: the types of each one by name.
pub(crate) type Namespaces = Vec<HashMap<String, TypeId>>;
