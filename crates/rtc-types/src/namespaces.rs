//! Namespaces of declarations: a `namespace` block of a declaration file, such as the `JSX`
//! namespace of `rt:ui/jsx-runtime`, holds types that qualified names reach (`JSX.Element`). A program's own
//! namespaces are `strict::namespace`; their values are not modelled.

use std::collections::HashMap;

use rtc_swc::ast::{
    Decl, Ident, IdentName, ModuleDecl, ModuleItem, Stmt, TsEntityName, TsModuleDecl, TsModuleName, TsNamespaceBody,
    TsType,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, Generic};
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

    /// What `left.member` names in a type: a member of an enum, or a type a namespace holds; TS2503 for an unknown
    /// namespace, TS2694 for a member it does not have, TS2749 for one that is only a value. Nothing is said of a name
    /// that an import could not resolve.
    pub(crate) fn qualified_type(&mut self, left: &TsEntityName, member: &IdentName) -> NamedType {
        if let TsEntityName::Ident(name) = left
            && let Some(members) = self.enum_members(&name.sym)
        {
            let found = members
                .into_iter()
                .find(|m| matches!(self.types.get(*m), Type::EnumMember { name, .. } if *name == *member.sym));
            if found.is_none() {
                self.missing_member(&name.sym, member);
            }
            return NamedType { ty: Some(found.unwrap_or(well_known::ERROR)), ..NamedType::default() };
        }
        let unknown = NamedType { ty: Some(well_known::ERROR), ..NamedType::default() };
        if let TsEntityName::Ident(name) = left
            && self.is_library_intl(name)
        {
            let named = self.type_of_intl(&member.sym);
            if named.ty.is_none() {
                self.missing_member(&name.sym, member);
                return unknown;
            }
            return named;
        }
        let Some(index) = self.namespace_of(left) else { return unknown };
        let mut found = self.namespaces[index].get(&*member.sym).cloned();
        // What a module that imports itself exports is known once it is all bound.
        if found.is_none()
            && let Some(module) = self.declared.namespace_modules.get(&index).copied()
        {
            found = self.exported_types(module).remove(&*member.sym);
        }
        match found {
            Some(named) if named.ty.is_some() => named,
            Some(named) if named.value => {
                let name = format!("{}.{}", entity_text(left), member.sym);
                let message = format!(
                    "'{name}' refers to a value, but is being used as a type here. Did you mean 'typeof {name}'?"
                );
                self.report_official(2749, Span { hi: member.span.hi, ..left.span() }, message);
                unknown
            }
            _ => {
                self.missing_member(&entity_text(left), member);
                unknown
            }
        }
    }

    /// What `left.member` names in a heritage clause: a name that is only a value is TS2694 there.
    pub(crate) fn extended_type(&mut self, left: &TsEntityName, member: &IdentName) -> NamedType {
        if let Some(index) = self.namespace_of(left)
            && let Some(named) = self.namespaces[index].get(&*member.sym)
            && named.ty.is_none()
            && named.value
        {
            self.missing_member(&entity_text(left), member);
            return NamedType { ty: Some(well_known::ERROR), ..NamedType::default() };
        }
        self.qualified_type(left, member)
    }

    /// Whether `name` is the namespace `Intl` of the library, which a value or a type of the program does not hide.
    pub(crate) fn is_library_intl(&self, name: &Ident) -> bool {
        &*name.sym == "Intl" && self.lookup_namespace("Intl").is_none()
    }

    fn missing_member(&mut self, namespace: &str, member: &IdentName) {
        let message = format!("Namespace '{namespace}' has no exported member '{}'.", member.sym);
        self.report_official(2694, member.span, message);
    }

    /// The namespace an entity name names: TS2503 for a name that is none, TS2694 for a member that is none.
    fn namespace_of(&mut self, name: &TsEntityName) -> Option<usize> {
        match name {
            TsEntityName::Ident(name) => {
                let found = self.lookup_namespace(&name.sym);
                if found.is_none() {
                    self.report_no_namespace(name);
                }
                found
            }
            TsEntityName::TsQualifiedName(qualified) => {
                if let Some(module) = self.module_named(name) {
                    return Some(self.module_table(module));
                }
                let outer = self.namespace_of(&qualified.left)?;
                let found = self.namespaces[outer].get(&*qualified.right.sym).and_then(|named| named.namespace);
                if found.is_none() {
                    self.missing_member(&entity_text(&qualified.left), &qualified.right);
                }
                found
            }
        }
    }

    /// Reports `name`, the first of a path to a type, when it is neither a namespace nor an enum.
    pub(crate) fn check_namespace(&mut self, name: &Ident) {
        if self.lookup_namespace(&name.sym).is_none() && self.enum_members(&name.sym).is_none() {
            self.report_no_namespace(name);
        }
    }

    /// Reports a name that is no namespace: TS2702 for a type, TS2503 for a name nothing declares.
    fn report_no_namespace(&mut self, name: &Ident) {
        // The types of the library's own namespaces (`Intl.NumberFormat`) are not modelled.
        if crate::builtins::lib_value(&name.sym) && self.lookup(&name.sym).is_none() {
            return;
        }
        // The object of a module in a cycle with this one is bound once every module is hoisted.
        let imported = |symbol: usize| self.is_imported_symbol(symbol) && self.symbols[symbol].alias.is_none();
        let declared = self.lookup_type_name(&name.sym);
        if declared == Some(well_known::ERROR) || self.lookup(&name.sym).is_some_and(imported) {
            return;
        }
        if declared.is_some() {
            let message = format!("'{}' only refers to a type, but is being used as a namespace here.", name.sym);
            self.report_official(2702, name.span, message);
        } else {
            self.report_official(2503, name.span, format!("Cannot find namespace '{}'.", name.sym));
        }
    }

    /// The namespace of the types a module exports, made the first time a path goes through its object.
    fn module_table(&mut self, module: usize) -> usize {
        if let Some((index, _)) = self.declared.namespace_modules.iter().find(|(_, m)| **m == module) {
            return *index;
        }
        let types = self.exported_types(module);
        let index = self.namespaces.len();
        self.namespaces.push(types);
        self.declared.namespace_modules.insert(index, module);
        index
    }

    /// The type a qualified name names, with the type arguments written after it.
    pub(crate) fn named_reference(&mut self, name: &str, named: NamedType, arguments: &[&TsType], at: Span) -> TypeId {
        let body = named.ty.unwrap_or(well_known::ERROR);
        let args: Vec<TypeId> = arguments.iter().map(|a| self.resolve(a)).collect();
        let takes_none = |g: &Generic| matches!(g, Generic::Instance(params, _) if params.is_empty());
        let Some(generic) = named.generic.filter(|g| !takes_none(g)) else {
            if !args.is_empty() && body != well_known::ERROR {
                self.report_official(2315, at, format!("Type '{name}' is not generic."));
            }
            return body;
        };
        let spans: Vec<Span> = arguments.iter().map(Spanned::span).collect();
        self.instantiate_generic(name, &generic, &args, &spans, at)
    }

    /// The name a member of an enum gives as a key (`[Size.Small]`): what its value spells. It is asked while types
    /// are built, before any expression has its type.
    pub(crate) fn enum_key_name(&self, key: &rtc_swc::ast::Expr) -> Option<String> {
        self.literal_name(self.enum_key_type(key)?)
    }

    /// The type of the member of an enum that `key` names.
    pub(crate) fn enum_key_type(&self, key: &rtc_swc::ast::Expr) -> Option<TypeId> {
        let rtc_swc::ast::Expr::Member(member) = key else { return None };
        let (rtc_swc::ast::Expr::Ident(owner), rtc_swc::ast::MemberProp::Ident(name)) =
            (member.obj.as_ref(), &member.prop)
        else {
            return None;
        };
        let members = self.enum_members(&owner.sym)?;
        let named =
            |ty: &TypeId| matches!(self.types.get(*ty), Type::EnumMember { name: own, .. } if *own == *name.sym);
        members.into_iter().find(named)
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

/// An entity name as it is written: `a.b`.
fn entity_text(name: &TsEntityName) -> String {
    match name {
        TsEntityName::Ident(name) => name.sym.to_string(),
        TsEntityName::TsQualifiedName(qualified) => {
            format!("{}.{}", entity_text(&qualified.left), qualified.right.sym)
        }
    }
}

/// What a namespace holds under a name.
#[derive(Clone, Debug, Default)]
pub(crate) struct NamedType {
    /// The type, if the name has one.
    pub ty: Option<TypeId>,
    /// How the type takes type arguments, when it is generic.
    pub generic: Option<Generic>,
    /// Whether the name is a value.
    pub value: bool,
    /// The namespace of that name, by its index in the table.
    pub namespace: Option<usize>,
}

/// The table of namespaces: what each one holds, by name.
pub(crate) type Namespaces = Vec<HashMap<String, NamedType>>;
