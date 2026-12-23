//! Declaration merging of interfaces (007 T013, FR-001): the declarations of one interface name in one list make one
//! type with the members of all of them. A property declared again must keep its type (TS2717), and a member the
//! bases of all of them give twice must be the same (TS2320, at the first declaration).

use std::collections::HashMap;

use rtc_swc::ast::{Decl, DefaultDecl, Expr, Lit, TsExprWithTypeArgs, TsInterfaceDecl, TsTypeElement};
use rtc_swc::common::{BytePos, Spanned};

use crate::binder::Checker;
use crate::check_decl::Hoisted;
use crate::intern::{Property, Type, TypeId};

/// A declaration: its file and where its name starts.
type DeclKey = (usize, BytePos);

/// The interfaces declared more than once in a list.
#[derive(Clone, Debug, Default)]
pub(crate) struct InterfaceMerges {
    /// The declarations of each such interface, in order, by its first one.
    groups: HashMap<DeclKey, Vec<TsInterfaceDecl>>,
    /// The first declaration of each later one.
    first_of: HashMap<DeclKey, DeclKey>,
}

/// The interface a hoisted declaration declares.
fn interface_of<'a>(item: &Hoisted<'a>) -> Option<&'a TsInterfaceDecl> {
    match *item {
        Hoisted::Decl(Decl::TsInterface(interface)) | Hoisted::Default(DefaultDecl::TsInterfaceDecl(interface)) => {
            Some(interface)
        }
        _ => None,
    }
}

/// What an enum that shares its name with another kind of declaration is told (TS2567).
pub(crate) const ENUM_CONFLICT: &str = "Enum declarations can only merge with namespace or other enum declarations.";

/// The names of the language's own types, which a type alias may not take.
const RESERVED_TYPE_NAMES: [&str; 11] =
    ["any", "unknown", "never", "void", "undefined", "string", "number", "boolean", "bigint", "symbol", "object"];

/// The message of TS2567, for an enum whose name another kind of declaration has.
pub(crate) const ENUM_CLASH: &str = "Enum declarations can only merge with namespace or other enum declarations.";

/// A declaration of a type name: an alias, an interface, a class or an enum, with where its name is.
pub(crate) fn declared_type_name(item: &Hoisted<'_>) -> Option<(String, bool, rtc_swc::common::Span)> {
    match *item {
        Hoisted::Decl(Decl::TsTypeAlias(alias)) => Some((alias.id.sym.to_string(), true, alias.id.span)),
        Hoisted::Decl(Decl::TsInterface(i)) | Hoisted::Default(DefaultDecl::TsInterfaceDecl(i)) => {
            Some((i.id.sym.to_string(), false, i.id.span))
        }
        Hoisted::Decl(Decl::Class(c)) => Some((c.ident.sym.to_string(), false, c.ident.span)),
        Hoisted::Decl(Decl::TsEnum(e)) => Some((e.id.sym.to_string(), false, e.id.span)),
        _ => None,
    }
}

/// The name of a declaration and its type parameters.
type Declared<'a> = (&'a rtc_swc::ast::Ident, Option<&'a rtc_swc::ast::TsTypeParamDecl>);

/// A property signature's name, when it is written as one.
fn signature_name(signature: &rtc_swc::ast::TsPropertySignature) -> Option<String> {
    match signature.key.as_ref() {
        Expr::Ident(ident) if !signature.computed => Some(ident.sym.to_string()),
        Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// Whether one of `members` declares property `name` as a `unique symbol`.
fn declares_unique(members: &[TsTypeElement], name: &str) -> bool {
    members.iter().any(|member| match member {
        TsTypeElement::TsPropertySignature(signature) if signature_name(signature).as_deref() == Some(name) => {
            signature.type_ann.as_deref().is_some_and(crate::enum_constants::is_unique_symbol)
        }
        _ => false,
    })
}

/// The names of the methods a declaration declares itself.
fn method_names(declaration: &TsInterfaceDecl) -> Vec<String> {
    declaration
        .body
        .body
        .iter()
        .filter_map(|member| match member {
            TsTypeElement::TsMethodSignature(method) if !method.computed => match method.key.as_ref() {
                Expr::Ident(ident) => Some(ident.sym.to_string()),
                Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

impl Checker {
    /// The overloads of a method declared again: those of the later declaration, then the earlier ones.
    fn merged_overloads(&mut self, later: TypeId, earlier: TypeId) -> TypeId {
        let (Type::Object { properties, calls: first }, Type::Object { calls: second, .. }) =
            (self.types.get(later).clone(), self.types.get(earlier).clone())
        else {
            return earlier;
        };
        let calls = first.into_iter().chain(second).collect();
        self.types.intern(Type::Object { properties, calls })
    }

    /// Records the interfaces of a list that share their name with one of its classes.
    pub(crate) fn pair_class_interfaces(&mut self, items: &[Hoisted<'_>]) {
        for item in items {
            let Hoisted::Decl(Decl::Class(class)) = *item else { continue };
            let same: Vec<TsInterfaceDecl> =
                items.iter().filter_map(interface_of).filter(|i| i.id.sym == class.ident.sym).cloned().collect();
            if !same.is_empty() {
                self.check_merged_members(Some(&class.class), &same.iter().collect::<Vec<_>>());
                let class = (&class.ident, class.class.type_params.as_deref());
                let interfaces = same.iter().map(|i| (&i.id, i.type_params.as_deref()));
                self.check_merged_type_params(&[class].into_iter().chain(interfaces).collect::<Vec<_>>());
            }
            if !same.is_empty() && class.class.type_params.is_none() {
                let id = self.class_id(class.ident.span, &class.ident.sym);
                self.declared.class_interfaces.insert(id, same);
            }
        }
    }

    /// The members the interfaces of class `id`'s name add to its instances.
    pub(crate) fn class_interface_members(&mut self, id: u32) -> Vec<Property> {
        let interfaces = self.declared.class_interfaces.get(&id).cloned().unwrap_or_default();
        let mut members = Vec::new();
        for interface in &interfaces {
            let ty = self.interface_type(interface);
            if let Type::Object { properties, .. } = self.types.get(ty).clone() {
                members.extend(properties);
            }
        }
        members
    }

    /// The names of the methods the interfaces of class `id`'s name add to its instances.
    pub(crate) fn class_interface_methods(&self, id: u32) -> Vec<String> {
        self.declared.class_interfaces.get(&id).into_iter().flatten().flat_map(method_names).collect()
    }

    /// Whether an interface of class `id`'s name extends another type.
    pub(crate) fn merged_interface_extends(&self, id: u32) -> bool {
        self.declared.class_interfaces.get(&id).into_iter().flatten().any(|interface| !interface.extends.is_empty())
    }

    /// Whether an interface adds its members to a class of its list.
    pub(crate) fn joins_class(&self, interface: &TsInterfaceDecl) -> bool {
        let lo = interface.id.span.lo;
        self.declared.class_interfaces.iter().any(|(id, interfaces)| {
            interfaces.iter().any(|i| i.id.span.lo == lo) && self.class_file(*id) == Some(self.file)
        })
    }

    /// The module that declares class `id`.
    fn class_file(&self, id: u32) -> Option<usize> {
        self.class_ids.iter().find(|(_, own)| **own == id).map(|((file, _), _)| *file)
    }

    fn interface_key(&self, interface: &TsInterfaceDecl) -> DeclKey {
        (self.file, interface.id.span.lo)
    }

    /// Records the interfaces of a list that are declared more than once.
    pub(crate) fn group_interfaces(&mut self, items: &[Hoisted<'_>]) {
        let mut groups: Vec<Vec<&TsInterfaceDecl>> = Vec::new();
        for interface in items.iter().filter_map(interface_of) {
            match groups.iter_mut().find(|g| g[0].id.sym == interface.id.sym) {
                Some(group) => group.push(interface),
                None => groups.push(vec![interface]),
            }
        }
        for group in groups.into_iter().filter(|g| g.len() > 1) {
            self.check_merged_members(None, &group);
            // Declarations of different type parameters do not merge (TS2428): each keeps its own.
            let parameters: Vec<Declared> = group.iter().map(|i| (&i.id, i.type_params.as_deref())).collect();
            if !self.check_merged_type_params(&parameters) {
                continue;
            }
            let first = self.interface_key(group[0]);
            for later in &group[1..] {
                let key = self.interface_key(later);
                self.declared.interface_merges.first_of.insert(key, first);
            }
            self.declared.interface_merges.groups.insert(first, group.into_iter().cloned().collect());
        }
    }

    /// TS2428 at each declaration of a merged type when they do not declare the same type parameters: as many, of the
    /// same names, with the same constraints; whether they do.
    fn check_merged_type_params(&mut self, group: &[Declared<'_>]) -> bool {
        let text = self.modules.get(self.file).map(|m| m.text.clone()).unwrap_or_default();
        let source = |span: rtc_swc::common::Span| {
            let (lo, hi) = (crate::binder::offset(span.lo) as usize, crate::binder::offset(span.hi) as usize);
            text.get(lo..hi).unwrap_or_default().to_owned()
        };
        let shape = |(_, type_params): &Declared<'_>| -> Vec<(String, Option<String>)> {
            type_params
                .iter()
                .flat_map(|p| &p.params)
                .map(|p| (p.name.sym.to_string(), p.constraint.as_ref().map(|c| source(c.span()))))
                .collect()
        };
        let first = shape(&group[0]);
        if group.iter().all(|declared| shape(declared) == first) {
            return true;
        }
        for (name, _) in group {
            let message = format!("All declarations of '{}' must have identical type parameters.", name.sym);
            self.report_official(2428, name.span, message);
        }
        false
    }

    /// The declarations of one type name in a list that may not share it: a type alias with any other is TS2300 at
    /// each; declarations that merge, some exported and some not, are TS2395 at each.
    pub(crate) fn check_type_declarations(&mut self, items: &[Hoisted<'_>]) {
        // A type alias may not take the name of a type of the language (TS2457).
        for item in items {
            if let Hoisted::Decl(Decl::TsTypeAlias(alias)) = item
                && RESERVED_TYPE_NAMES.contains(&&*alias.id.sym)
            {
                let message = format!("Type alias name cannot be '{}'.", alias.id.sym);
                self.report_official(2457, alias.id.span, message);
            }
        }
        let declarations: Vec<(String, bool, rtc_swc::common::Span)> =
            items.iter().filter_map(declared_type_name).collect();
        let enum_names: Vec<rtc_swc::common::Span> = items
            .iter()
            .filter_map(|item| match item {
                Hoisted::Decl(Decl::TsEnum(e)) => Some(e.id.span),
                _ => None,
            })
            .collect();
        for (name, alias, span) in &declarations {
            let same: Vec<&(String, bool, rtc_swc::common::Span)> =
                declarations.iter().filter(|(other, ..)| other == name).collect();
            if same.len() < 2 {
                continue;
            }
            if Self::enum_clash(items, name) {
                self.report_numbered(crate::codes::DUPLICATE, 2567, *span, ENUM_CLASH.to_owned());
                continue;
            }
            let exported = |s: &rtc_swc::common::Span| self.declared.exported_names.contains(&(self.file, s.lo));
            let mixed = same.iter().any(|(_, _, s)| exported(s)) && !same.iter().all(|(_, _, s)| exported(s));
            // A class or a value of an enum's name is reported where its value is declared.
            let enums = same.iter().filter(|(_, _, s)| enum_names.contains(s)).count();
            if enums > 0 && enums < same.len() {
                continue;
            }
            let message = if mixed {
                (
                    2395,
                    format!(
                        "Individual declarations in merged declaration '{name}' must be all exported or all local."
                    ),
                )
            } else if *alias || same.iter().any(|(_, a, _)| *a) {
                (2300, format!("Duplicate identifier '{name}'."))
            } else {
                continue;
            };
            self.report_official(message.0, *span, message.1);
        }
    }

    /// Whether an enum shares its name with an interface or a type alias of its list, with which it cannot merge; a
    /// class or a value of that name is reported where it is declared.
    fn enum_clash(items: &[Hoisted<'_>], name: &str) -> bool {
        let mut kinds = items.iter().filter_map(|item| match item {
            Hoisted::Decl(Decl::TsEnum(e)) if *e.id.sym == *name => Some(true),
            Hoisted::Decl(Decl::TsInterface(i)) if *i.id.sym == *name => Some(false),
            Hoisted::Decl(Decl::TsTypeAlias(a)) if *a.id.sym == *name => Some(false),
            _ => None,
        });
        let Some(first) = kinds.next() else { return false };
        kinds.any(|kind| kind != first)
    }

    /// Whether `interface` repeats one declared before it in its list.
    pub(crate) fn is_later_interface(&self, interface: &TsInterfaceDecl) -> bool {
        self.declared.interface_merges.first_of.contains_key(&self.interface_key(interface))
    }

    /// Whether a hoisted declaration is a later declaration of an interface or an enum.
    pub(crate) fn is_later_hoisted(&self, item: &Hoisted<'_>) -> bool {
        if let Hoisted::Decl(Decl::TsEnum(decl)) = item {
            return self.is_later_enum(decl);
        }
        interface_of(item).is_some_and(|interface| self.is_later_interface(interface))
    }

    /// The declarations `interface` is merged with, itself included, in order.
    fn interface_group(&self, interface: &TsInterfaceDecl) -> Vec<TsInterfaceDecl> {
        let key = self.interface_key(interface);
        let first = self.declared.interface_merges.first_of.get(&key).copied().unwrap_or(key);
        self.declared.interface_merges.groups.get(&first).cloned().unwrap_or_else(|| vec![interface.clone()])
    }

    /// The type an interface name has: the members of all its declarations, the first one's for a property
    /// declared again, and the signatures of a later declaration before those of an earlier one.
    pub(crate) fn declared_interface_type(&mut self, interface: &TsInterfaceDecl) -> TypeId {
        let Some((_, generic)) = self.lookup_generic(&interface.id.sym) else {
            return self.open_interface_type(interface);
        };
        let this = self.this_type(generic);
        let open = self.with_this_type(Some(this), |c| c.open_interface_type(interface));
        self.close_this(generic, open)
    }

    fn open_interface_type(&mut self, interface: &TsInterfaceDecl) -> TypeId {
        let group = self.interface_group(interface);
        if group.len() == 1 {
            return self.interface_type(interface);
        }
        let mut properties: Vec<Property> = Vec::new();
        let mut calls = Vec::new();
        for declaration in &group {
            let ty = self.interface_type(declaration);
            let Type::Object { calls: their_calls, .. } = self.types.get(ty).clone() else { continue };
            let theirs = self.types.declared_properties(ty);
            let methods = method_names(declaration);
            for property in theirs {
                match properties.iter().position(|p| p.name == property.name) {
                    // A method declared again adds its overloads before the earlier ones.
                    Some(at) if methods.contains(&property.name) => {
                        let merged = self.merged_overloads(property.ty, properties[at].ty);
                        properties[at] = Property { ty: merged, ..properties[at].clone() };
                    }
                    Some(_) => {}
                    None => properties.push(property),
                }
            }
            calls.splice(0..0, their_calls);
        }
        self.types.object(properties, calls)
    }

    /// The heritage clauses of all the declarations of `interface`, and the members they declare themselves.
    pub(crate) fn merged_heritage(&mut self, interface: &TsInterfaceDecl) -> (Vec<TsExprWithTypeArgs>, Vec<Property>) {
        let group = self.interface_group(interface);
        let clauses = group.iter().flat_map(|d| d.extends.iter().cloned()).collect();
        let mut own = Vec::new();
        for declaration in &group {
            let ty = self.object_type(&declaration.body.body, true);
            if let Type::Object { properties, .. } = self.types.get(ty).clone() {
                own.extend(properties);
            }
        }
        (clauses, own)
    }

    /// What a property gives when it is read: `undefined` too when it is optional.
    fn read_type(&mut self, property: &Property) -> TypeId {
        if property.optional {
            self.types.union(&[property.ty, crate::intern::well_known::UNDEFINED])
        } else {
            property.ty
        }
    }

    /// TS2717 at each property of a later declaration of an interface that an earlier one declares with another
    /// type.
    pub(crate) fn check_redeclared_properties(&mut self, interface: &TsInterfaceDecl) {
        if !self.is_later_interface(interface) {
            return;
        }
        let earlier: Vec<TsInterfaceDecl> =
            self.interface_group(interface).into_iter().take_while(|d| d.id.span.lo != interface.id.span.lo).collect();
        let mut declared: Vec<Property> = Vec::new();
        for declaration in &earlier {
            let ty = self.object_type(&declaration.body.body, true);
            if let Type::Object { properties, .. } = self.types.get(ty).clone() {
                declared.extend(properties);
            }
        }
        self.check_same_types(&declared, &earlier, interface);
    }

    /// TS2717 at each property of the interfaces of class `id`'s name that the class declares with another type.
    pub(crate) fn check_class_redeclared(&mut self, id: u32, class: &rtc_swc::ast::Class) {
        let Some(interfaces) = self.declared.class_interfaces.get(&id).cloned() else { return };
        let own: Vec<String> = class.body.iter().filter_map(crate::member_merges::property_name).collect();
        let Type::Object { properties, .. } = self.types.get(self.classes[id as usize].instance).clone() else {
            return;
        };
        self.check_merged_bases(id, &interfaces);
        let declared: Vec<Property> = properties.into_iter().filter(|p| own.contains(&p.name)).collect();
        for interface in &interfaces {
            self.check_same_types(&declared, &[], interface);
        }
    }

    /// TS2717 at each property of `interface` that has another type in `declared`, the properties of the declarations
    /// before it, of which `earlier` are interfaces.
    fn check_same_types(&mut self, declared: &[Property], earlier: &[TsInterfaceDecl], interface: &TsInterfaceDecl) {
        let ty = self.object_type(&interface.body.body, true);
        let Type::Object { properties: mine, .. } = self.types.get(ty).clone() else { return };
        for member in &interface.body.body {
            let TsTypeElement::TsPropertySignature(signature) = member else { continue };
            let Some(name) = signature_name(signature) else { continue };
            // A method of the name is TS2300 at both.
            if earlier.iter().any(|declaration| method_names(declaration).contains(&name)) {
                continue;
            }
            let Some(first) = declared.iter().find(|p| p.name == name).map(|p| self.read_type(p)) else { continue };
            let Some(here) = mine.iter().find(|p| p.name == name).map(|p| self.read_type(p)) else { continue };
            // `unique symbol`, which reads as `symbol`, is a type of its own at each declaration.
            let earlier_unique = earlier.iter().any(|d| declares_unique(&d.body.body, &name));
            let unique = earlier_unique || declares_unique(&interface.body.body, &name);
            if !unique
                && self.relations.assignable(&mut self.types, first, here)
                && self.relations.assignable(&mut self.types, here, first)
            {
                continue;
            }
            let (first, here) = (self.types.display(first), self.types.display(here));
            let message = format!(
                "Subsequent property declarations must have the same type.  Property '{name}' must be of type '{first}', but here has type '{here}'."
            );
            self.report_official(2717, signature.key.span(), message);
        }
    }
}
