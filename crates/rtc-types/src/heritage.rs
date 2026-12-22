//! Heritage clauses (007 T013, FR-001): an interface has the members of the interfaces it extends, and its own
//! members must fit theirs (TS2430); a class must fit the interfaces it implements (TS2420), and its members those
//! of its base class (TS2416).

use rtc_swc::ast::{Class, ClassMember, Expr, TsExprWithTypeArgs, TsInterfaceDecl};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::{Access, Property, Type, TypeId};

impl Checker {
    /// The type of an interface: the members of the interfaces it extends, then its own, which replace theirs.
    pub(crate) fn interface_type(&mut self, interface: &TsInterfaceDecl) -> TypeId {
        let (mine, my_calls) = self.object_members(&interface.body.body, true);
        let mut properties: Vec<Property> = Vec::new();
        let mut calls = Vec::new();
        for clause in &interface.extends {
            let Some(parent) = self.heritage_type(clause) else { continue };
            match self.types.get(parent).clone() {
                Type::Object { calls: inherited_calls, .. } => {
                    for property in self.types.declared_properties(parent) {
                        properties.retain(|p| p.name != property.name);
                        properties.push(property);
                    }
                    calls.extend(inherited_calls);
                }
                Type::Error => {}
                // An interface extends object types only (TS2312).
                _ => {
                    let message = "An interface can only extend an object type or intersection of object types with statically known members.";
                    self.report_official(2312, clause.expr.span(), message.to_owned());
                }
            }
        }
        for property in mine {
            properties.retain(|p| p.name != property.name);
            properties.push(property);
        }
        if !my_calls.is_empty() {
            calls = my_calls;
        }
        self.types.object(properties, calls)
    }

    /// The type a heritage clause names, instantiated by its type arguments; an unknown name is reported where the
    /// type is resolved.
    fn heritage_type(&mut self, clause: &TsExprWithTypeArgs) -> Option<TypeId> {
        // A qualified name (`Shapes.Shape`) names a type of a namespace or of a module imported as one.
        if let Expr::Member(member) = clause.expr.as_ref()
            && let (Expr::Ident(namespace), rtc_swc::ast::MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop)
        {
            let ty = self.qualified_type(namespace, &name.sym, name.span);
            return (ty != crate::intern::well_known::ERROR).then(|| self.types.expand(ty));
        }
        let Expr::Ident(ident) = clause.expr.as_ref() else { return None };
        if self.lookup_type_name(&ident.sym).is_none() {
            return self.library_base(ident, clause);
        }
        // An unknown name is TS2304, as in any other type reference.
        let body = self.named_type(ident);
        if body == crate::intern::well_known::ERROR {
            return None;
        }
        let arguments: Vec<&rtc_swc::ast::TsType> =
            clause.type_args.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let args: Vec<TypeId> = arguments.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<Span> = arguments.iter().map(Spanned::span).collect();
        match self.lookup_generic(&ident.sym) {
            Some((params, generic)) if !params.is_empty() => {
                let instance = self.instantiate_named(&ident.sym, generic, &params, &args, &spans, clause.span);
                if instance == crate::intern::well_known::ERROR {
                    return Some(instance);
                }
                let map: Vec<(u32, TypeId)> = params.into_iter().zip(self.with_defaults(generic, &args)).collect();
                let parent = self.types.generic_body(generic);
                let shown = self.types.display(instance);
                let ty = self.inherit_this(parent, &map);
                self.types.set_name(ty, &shown);
                Some(ty)
            }
            _ => {
                let ty = self.inherit_this(body, &[]);
                if ty != body {
                    self.types.set_name(ty, &ident.sym);
                }
                Some(ty)
            }
        }
    }

    /// The type of the library a heritage clause names: the array types, the iterators and the declared ones.
    fn library_base(&mut self, name: &rtc_swc::ast::Ident, clause: &TsExprWithTypeArgs) -> Option<TypeId> {
        let args: Vec<TypeId> =
            clause.type_args.iter().flat_map(|a| &a.params).map(AsRef::as_ref).map(|a| self.resolve(a)).collect();
        match (&*name.sym, args.as_slice()) {
            (array @ ("Array" | "ReadonlyArray"), [element]) => {
                let array = self.types.intern(Type::Array { element: *element, readonly: array == "ReadonlyArray" });
                Some(self.array_base(array))
            }
            (iterator @ ("Iterator" | "Iterable" | "IterableIterator"), [element, ..]) => {
                Some(self.iterator_base(iterator, *element))
            }
            _ => {
                let (ty, generic) = self.library_type(&name.sym)?;
                let Some(generic) = generic else { return Some(ty) };
                let instance = self.instantiate_generic(&name.sym, &generic, &args, &[], clause.span);
                Some(self.types.expand(instance))
            }
        }
    }

    /// TS2430: a member of the interface that does not fit the member of an interface it extends.
    pub(crate) fn check_interface_heritage(&mut self, interface: &TsInterfaceDecl) {
        let itself = self.lookup_generic(&interface.id.sym).and_then(|(_, generic)| {
            let this = self.this_type(generic);
            self.itself_of(this)
        });
        self.with_this_type(itself, |c| c.check_inherited_members(interface));
    }

    fn check_inherited_members(&mut self, interface: &TsInterfaceDecl) {
        let own = self.object_type(&interface.body.body, true);
        let Type::Object { properties: mine, .. } = self.types.get(own).clone() else { return };
        // The members all the declarations inherit are compared once, at the first one.
        if !self.is_later_interface(interface) {
            let (clauses, own) = self.merged_heritage(interface);
            self.check_inherited_identical(&interface.id, &clauses, &own);
        }
        for parent in &interface.extends {
            let Some(parent_type) = self.heritage_type(parent) else { continue };
            let Type::Object { properties: theirs, .. } = self.types.get(parent_type).clone() else { continue };
            // Construct signatures are not compared as members: a derived interface adds overloads.
            let clash = mine.iter().filter(|p| !crate::library::is_hidden(&p.name)).any(|p| {
                theirs.iter().any(|q| q.name == p.name && !self.relations.assignable(&mut self.types, p.ty, q.ty))
            });
            if clash {
                let parent_name = self.types.display(parent_type);
                let message =
                    format!("Interface '{}' incorrectly extends interface '{parent_name}'.", interface.id.sym);
                self.report_numbered(codes::NOT_ASSIGNABLE, 2430, interface.id.span, message);
            }
        }
    }

    /// TS2320 when two interfaces `interface` extends give a member it does not declare itself different types,
    /// optionality or readonliness.
    fn check_inherited_identical(
        &mut self,
        name: &rtc_swc::ast::Ident,
        clauses: &[TsExprWithTypeArgs],
        mine: &[Property],
    ) {
        let mut seen: Vec<(String, Property)> = Vec::new();
        for clause in clauses {
            let Some(parent) = self.heritage_type(clause) else { continue };
            let Type::Object { properties, .. } = self.types.get(parent).clone() else { continue };
            let shown = self.clause_name(clause);
            let written = |p: &Property| p.name != crate::library::CLASS && mine.iter().all(|m| m.name != p.name);
            for property in properties.into_iter().filter(written) {
                let earlier = seen.iter().find(|(_, p)| p.name == property.name).cloned();
                match earlier {
                    Some((first, theirs)) if !self.identical_property(&theirs, &property) => {
                        let message = format!(
                            "Interface '{}' cannot simultaneously extend types '{first}' and '{shown}'.",
                            name.sym
                        );
                        self.report_official(2320, name.span, message);
                        return;
                    }
                    Some(_) => {}
                    None => seen.push((shown.clone(), property)),
                }
            }
        }
    }

    /// Whether two inherited members are the same: one type each way, and the same optionality and readonliness.
    fn identical_property(&mut self, a: &Property, b: &Property) -> bool {
        a.optional == b.optional
            && a.readonly == b.readonly
            && self.relations.assignable(&mut self.types, a.ty, b.ty)
            && self.relations.assignable(&mut self.types, b.ty, a.ty)
    }

    /// A heritage clause as messages write it: its name and its type arguments.
    fn clause_name(&mut self, clause: &TsExprWithTypeArgs) -> String {
        let name = match clause.expr.as_ref() {
            Expr::Ident(ident) => ident.sym.to_string(),
            Expr::Member(member) => match (member.obj.as_ref(), &member.prop) {
                (Expr::Ident(namespace), rtc_swc::ast::MemberProp::Ident(name)) => {
                    format!("{}.{}", namespace.sym, name.sym)
                }
                _ => String::new(),
            },
            _ => String::new(),
        };
        let Some(args) = &clause.type_args else { return name };
        let resolved: Vec<TypeId> = args.params.iter().map(|a| self.resolve(a)).collect();
        let shown: Vec<String> = resolved.into_iter().map(|t| self.types.display(t)).collect();
        format!("{name}<{}>", shown.join(", "))
    }

    /// The type arguments of `extends Base<…>`, as a reference to the type `Base` takes them: TS2314 for a generic
    /// base given too few or too many, TS2344 for one that breaks its constraint, TS2315 for a base that is not
    /// generic.
    fn check_base_type_arguments(&mut self, class: &Class) {
        let Some(Expr::Ident(base)) = class.super_class.as_deref() else { return };
        if self.lookup_type_name(&base.sym).is_none() {
            return;
        }
        let arguments: Vec<&rtc_swc::ast::TsType> =
            class.super_type_params.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let args: Vec<TypeId> = arguments.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<Span> = arguments.iter().map(|a| Spanned::span(*a)).collect();
        let end = class.super_type_params.as_ref().map_or(base.span.hi, |a| a.span.hi);
        let at = Span { lo: base.span.lo, hi: end };
        match self.lookup_generic(&base.sym) {
            Some((params, generic)) if !params.is_empty() => {
                self.instantiate_named(&base.sym, generic, &params, &args, &spans, at);
            }
            _ if !args.is_empty() => {
                self.report_official(2315, at, format!("Type '{}' is not generic.", base.sym));
            }
            _ => {}
        }
    }

    /// TS2416 for a member that does not fit the same member of the base or of an interface the class implements;
    /// TS2420 for an interface the class does not fit otherwise (a member it lacks).
    pub(crate) fn check_class_heritage(&mut self, id: u32, class: &Class, name_span: Span) {
        self.check_base_type_arguments(class);
        let info = self.classes[id as usize].clone();
        let generic = self.class_generic(id, class);
        let this = self.this_type(generic);
        let mine = self.seen_from(info.instance, this);
        for implemented in &class.implements {
            let Some(interface) = self.heritage_type(implemented) else { continue };
            let fits = self.relations.assignable(&mut self.types, mine, interface);
            let shown = self.types.display(interface);
            if fits {
                self.mismatched_members(class, mine, interface, (&info.name, &shown));
                continue;
            }
            if !self.mismatched_members(class, mine, interface, (&info.name, &shown)) {
                let message = format!("Class '{}' incorrectly implements interface '{shown}'.", info.name);
                self.report_numbered(codes::NOT_ASSIGNABLE, 2420, name_span, message);
            }
        }
        let Some(base) = info.base else { return };
        let base_info = self.classes[base as usize].clone();
        let args: Vec<TypeId> =
            class.super_type_params.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
        let map: Vec<(u32, TypeId)> =
            base_info.construct.type_params.iter().copied().zip(args.iter().copied()).collect();
        let theirs = self.inherit_this(base_info.instance, &map);
        let shown: Vec<String> = args.iter().map(|a| self.types.display(*a)).collect();
        let shown = if shown.is_empty() { base_info.name } else { format!("{}<{}>", base_info.name, shown.join(", ")) };
        self.mismatched_members(class, mine, theirs, (&info.name, &shown));
    }

    /// TS2416 at each instance member of `class` that `theirs` has with a type the member does not fit; whether
    /// there was one.
    fn mismatched_members(&mut self, class: &Class, mine: TypeId, theirs: TypeId, (name, base): (&str, &str)) -> bool {
        let Type::Object { properties: theirs, .. } = self.types.get(theirs).clone() else { return false };
        let instance = mine;
        let Type::Object { properties: mine, .. } = self.types.get(mine).clone() else { return false };
        let mut found = false;
        for member in &class.body {
            let (key, is_static) = match member {
                ClassMember::ClassProp(p) => (&p.key, p.is_static),
                ClassMember::Method(m) => (&m.key, m.is_static),
                _ => continue,
            };
            let Some(member_name) = prop_name(key).filter(|_| !is_static) else { continue };
            let (Some(own), Some(other)) =
                (mine.iter().find(|p| p.name == member_name), theirs.iter().find(|p| p.name == member_name))
            else {
                continue;
            };
            let inferred = self.inferred_member(instance, &member_name);
            if !self.relations.assignable(&mut self.types, inferred.unwrap_or(own.ty), other.ty) {
                let message = format!(
                    "Property '{member_name}' in type '{name}' is not assignable to the same property in base type '{base}'."
                );
                self.report_numbered(codes::NOT_ASSIGNABLE, 2416, key.span(), message);
                found = true;
            }
        }
        found
    }
}

impl Checker {
    /// TS2415 at a derived class's name when one of its own members clashes with the base's by access: both declare
    /// a private property of one name, or it narrows a public or protected property of the base. `#names` never
    /// clash.
    pub(crate) fn check_base_access(&mut self, id: u32, name_span: Span) {
        let Some(base) = self.classes[id as usize].base else { return };
        let (derived, base_info) = (self.classes[id as usize].clone(), self.classes[base as usize].clone());
        let properties = |ty: TypeId| match self.types.get(ty) {
            Type::Object { properties, .. } => properties.clone(),
            _ => Vec::new(),
        };
        let (mine, theirs) = (properties(derived.instance), properties(base_info.instance));
        let (class, parent) = (&derived.name, &base_info.name);
        // A `#name` is the class's own: a derived class's `#name` is another one.
        let conflict = theirs.iter().filter(|p| !p.name.starts_with('#')).find_map(|their| {
            let my = mine.iter().find(|p| p.name == their.name && p.access != their.access)?;
            let name = &their.name;
            match (their.access, my.access) {
                (Access::Private(_), _) => {
                    Some(format!("Types have separate declarations of a private property '{name}'."))
                }
                (Access::Protected(_) | Access::Public, Access::Private(_)) => {
                    Some(format!("Property '{name}' is private in type '{class}' but not in type '{parent}'."))
                }
                (Access::Public, Access::Protected(_)) => {
                    Some(format!("Property '{name}' is protected in type '{class}' but public in type '{parent}'."))
                }
                _ => None,
            }
        });
        if let Some(reason) = conflict {
            let message = format!("Class '{class}' incorrectly extends base class '{parent}'.\n  {reason}");
            self.report_official(2415, name_span, message);
        }
    }
}
