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
        let ty = self.qualified_type(namespace, &name.right.sym, name.right.span);
        let module = self
            .lookup_namespace(&namespace.sym)
            .and_then(|index| self.declared.namespace_modules.get(&index))
            .copied();
        let Some(generic) = module.and_then(|m| self.exported_generic(m, &name.right.sym)) else { return ty };
        let written: Vec<&rtc_swc::ast::TsType> =
            reference.type_params.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let args: Vec<TypeId> = written.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<rtc_swc::common::Span> = written.iter().map(|a| rtc_swc::common::Spanned::span(*a)).collect();
        self.instantiate_generic(&name.right.sym, &generic, &args, &spans, reference.span)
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
