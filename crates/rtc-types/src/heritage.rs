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
            for part in self.types.conjuncts(parent) {
                let part = self.array_as_object(part);
                match self.types.get(part).clone() {
                    Type::Object { calls: inherited_calls, .. } => {
                        for property in self.types.declared_properties(part) {
                            properties.retain(|p| p.name != property.name);
                            properties.push(property);
                        }
                        calls.extend(inherited_calls);
                    }
                    Type::Error => {}
                    // The keys of a type that is still being built are not known.
                    Type::Utility { name, .. } if crate::waiting_places::waits_at_place(&name) => {}
                    // An interface extends object types only (TS2312).
                    _ => {
                        let message = "An interface can only extend an object type or intersection of object types with statically known members.";
                        self.report_official(2312, clause.expr.span(), message.to_owned());
                    }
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
    pub(crate) fn heritage_type(&mut self, clause: &TsExprWithTypeArgs) -> Option<TypeId> {
        // A qualified name (`Shapes.Shape`) names a type of a namespace or of a module imported as one.
        if let Expr::Member(member) = clause.expr.as_ref()
            && let (Expr::Ident(namespace), rtc_swc::ast::MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop)
        {
            let namespace = rtc_swc::ast::TsEntityName::Ident(namespace.clone());
            let named = self.extended_type(&namespace, name);
            let arguments: Vec<&rtc_swc::ast::TsType> =
                clause.type_args.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
            let ty = self.named_reference(&name.sym, named, &arguments, clause.span);
            return (ty != crate::intern::well_known::ERROR).then(|| self.types.expand(ty));
        }
        let Expr::Ident(ident) = clause.expr.as_ref() else { return None };
        // `extends Array<T>`: the members of the array.
        if (&*ident.sym == "Array" || &*ident.sym == "ReadonlyArray") && self.lookup_type_name(&ident.sym).is_none() {
            let element = clause.type_args.as_ref().and_then(|a| a.params.first()).map(|t| self.resolve(t))?;
            let array = Type::Array { element, readonly: &*ident.sym == "ReadonlyArray" };
            let array = self.types.intern(array);
            return Some(self.array_as_object(array));
        }
        let arguments: Vec<&rtc_swc::ast::TsType> =
            clause.type_args.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        if self.is_utility(&ident.sym) {
            return self.extended_utility(&ident.sym, &arguments, clause.span);
        }
        // An unknown name is TS2304, as in any other type reference.
        let body = self.named_type(ident);
        if body == crate::intern::well_known::ERROR {
            return None;
        }
        let args: Vec<TypeId> = arguments.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<Span> = arguments.iter().map(Spanned::span).collect();
        match self.lookup_generic(&ident.sym).or_else(|| self.undeclared_generic(&ident.sym)) {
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
                    let shown = self.shown_name(&ident.sym);
                    self.types.set_name(ty, shown);
                }
                Some(ty)
            }
        }
    }

    /// The type of the utility type `name` that the clause at `span` gives `arguments`.
    fn extended_utility(&mut self, name: &str, arguments: &[&rtc_swc::ast::TsType], span: Span) -> Option<TypeId> {
        let args: Vec<TypeId> = arguments.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<Span> = arguments.iter().map(Spanned::span).collect();
        let ty = self.written_utility(name, &args, &spans, span);
        (ty != crate::intern::well_known::ERROR).then(|| self.types.expand(ty))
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
            let clash = mine.iter().filter(|p| !crate::intern::is_signature_key(&p.name)).any(|p| {
                let same = theirs.iter().find(|q| q.name == p.name);
                same.is_some_and(|q| p.access != q.access || !self.relations.assignable(&mut self.types, p.ty, q.ty))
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
            let written =
                |p: &Property| p.name != crate::inferred_members::CLASS && mine.iter().all(|m| m.name != p.name);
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
        a.access == b.access
            && a.optional == b.optional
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
        let Some(Expr::Ident(base)) = class.super_class.as_deref() else {
            return self.check_computed_base_arguments(class);
        };
        let declared = self.lookup_type_name(&base.sym);
        // The import of a name that no module gives has its own error.
        if declared == Some(crate::intern::well_known::ERROR) {
            return;
        }
        let library = declared.is_none();
        if library {
            // TS2508 says when no constructor takes them.
            let base = class.super_type_params.as_ref().and_then(|_| self.library_base(&base.sym));
            if base.is_none_or(|base| self.library_constructs(class, base).is_empty()) {
                return;
            }
        }
        let arguments: Vec<&rtc_swc::ast::TsType> =
            class.super_type_params.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let args: Vec<TypeId> = arguments.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<Span> = arguments.iter().map(|a| Spanned::span(*a)).collect();
        let end = class.super_type_params.as_ref().map_or(base.span.hi, |a| a.span.hi);
        let at = Span { lo: base.span.lo, hi: end };
        let generic = if library { self.undeclared_generic(&base.sym) } else { self.lookup_generic(&base.sym) };
        match generic {
            Some((params, generic)) if !params.is_empty() => {
                self.instantiate_named(&base.sym, generic, &params, &args, &spans, at);
            }
            _ if !args.is_empty() => {
                self.report_official(2315, at, format!("Type '{}' is not generic.", base.sym));
            }
            _ => {}
        }
    }

    /// The type arguments of a base that an expression gives, as `extends make()<string>`: the class it makes takes as
    /// many as it declares (TS2314), or none (TS2315).
    fn check_computed_base_arguments(&mut self, class: &Class) {
        let Some(base) = class.super_class.as_deref() else { return };
        let Some(ty) = self.ir.type_of(self.file, base) else { return };
        let Type::Class(id) = *self.types.get(ty) else { return };
        if self.fits_base(class, id) {
            return;
        }
        let params = self.classes[id as usize].construct.type_params.clone();
        let most = params.len();
        let least = params.iter().filter(|param| self.types.type_default(**param).is_none()).count();
        let name = self.classes[id as usize].name.clone();
        let end = class.super_type_params.as_ref().map_or(base.span().hi, |args| args.span.hi);
        let at = Span { lo: base.span().lo, hi: end };
        let (official, message) = if most == 0 {
            (2315, format!("Type '{name}' is not generic."))
        } else if least == most {
            (2314, format!("Generic type '{name}' requires {most} type argument(s)."))
        } else {
            (2707, format!("Generic type '{name}' requires between {least} and {most} type arguments."))
        };
        self.report_official(official, at, message);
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
            if matches!(self.types.get(interface), Type::Param(_)) || self.is_primitive(interface) {
                let message = "A class can only implement an object type or intersection of object types with statically known members.";
                self.report_official(2422, implemented.span, message.to_owned());
                continue;
            }
            let shown = self.types.display(interface);
            let interface = self.reached_by(id, mine, interface);
            let fits = self.relations.assignable(&mut self.types, mine, interface);
            if fits {
                self.mismatched_members(class, mine, interface, (id, &shown));
                continue;
            }
            if !self.mismatched_members(class, mine, interface, (id, &shown)) {
                let message = format!("Class '{}' incorrectly implements interface '{shown}'.", info.name);
                self.report_numbered(codes::NOT_ASSIGNABLE, 2420, name_span, message);
            }
        }
        let Some(base) = info.base else { return };
        let base_info = self.classes[base as usize].clone();
        let map = self.base_argument_map(class, base);
        let theirs = self.inherit_this(base_info.instance, &map);
        let shown: Vec<String> = map.iter().map(|(_, ty)| self.types.display(*ty)).collect();
        let shown = if shown.is_empty() { base_info.name } else { format!("{}<{}>", base_info.name, shown.join(", ")) };
        if !self.mismatched_members(class, mine, theirs, (id, &shown)) {
            self.check_whole_base((id, base), (mine, theirs), name_span);
        }
    }

    /// The type `interface`, which class `id` implements, with the protected members of the ancestors of the class
    /// that its instances, of type `mine`, have as public ones: a class may make public what it inherits.
    fn reached_by(&mut self, id: u32, mine: TypeId, interface: TypeId) -> TypeId {
        let opened = self.types.expand(interface);
        let Type::Object { mut properties, calls } = self.types.get(opened).clone() else { return interface };
        let own = self.members_of(mine);
        let mut found = false;
        for property in &mut properties {
            let is_public = own.iter().any(|p| p.name == property.name && p.access == Access::Public);
            if let Access::Protected(owner) = property.access
                && is_public
                && owner != id
                && self.derives(id, owner)
            {
                property.access = Access::Public;
                found = true;
            }
        }
        if found { self.types.intern(Type::Object { properties, calls }) } else { interface }
    }

    /// TS2320 at an interface of class `id`'s name that extends a type with a member the base of the class has with
    /// another type.
    pub(crate) fn check_merged_bases(&mut self, id: u32, interfaces: &[TsInterfaceDecl]) {
        let Some(base) = self.classes[id as usize].base else { return };
        let inherited = self.members_of(self.classes[base as usize].instance);
        for interface in interfaces {
            for clause in &interface.extends {
                let Some(parent) = self.heritage_type(clause) else { continue };
                let opened = self.types.expand(parent);
                let differs = self.members_of(opened).iter().any(|own| {
                    let theirs =
                        inherited.iter().find(|p| p.name == own.name && p.name != crate::inferred_members::CLASS);
                    theirs.is_some_and(|theirs| !self.identical_property(own, theirs))
                });
                if differs {
                    let (name, shown) = (&interface.id.sym, self.clause_name(clause));
                    let first = &self.classes[base as usize].name;
                    let message =
                        format!("Interface '{name}' cannot simultaneously extend types '{first}' and '{shown}'.");
                    self.report_official(2320, interface.id.span, message);
                }
            }
        }
    }

    /// The parts of class `id` its members do not show one by one: TS2415 when its instance does not fit the
    /// base's (a parameter property of another type), and TS2417 when its statics do not fit the base's.
    fn check_whole_base(&mut self, (id, base): (u32, u32), (mine, theirs): (TypeId, TypeId), name_span: Span) {
        let (class, parent) = (self.classes[id as usize].name.clone(), self.classes[base as usize].name.clone());
        let (own, inherited) = (self.members_of(mine), self.members_of(theirs));
        if access_conflict((&own, &class), (&inherited, &parent)).is_some() {
            return;
        }
        if let Some(name) = self.unfit_member(&own, &inherited) {
            let message = format!(
                "Class '{class}' incorrectly extends base class '{parent}'.\n  Types of property '{name}' are incompatible."
            );
            self.report_official(2415, name_span, message);
            return;
        }
        let (class, parent) = (format!("typeof {class}"), format!("typeof {parent}"));
        let (mut own, mut inherited) = (self.static_members(id), self.static_members(base));
        if let Some((mine, theirs)) = self.library_prototypes(id, base) {
            own.push(mine);
            inherited.push(theirs);
        }
        let reason = access_conflict((&own, &class), (&inherited, &parent)).or_else(|| {
            let name = self.unfit_member(&own, &inherited)?;
            Some(format!("Types of property '{name}' are incompatible."))
        });
        if let Some(reason) = reason {
            let message = format!(
                "Class static side '{class}' incorrectly extends base class static side '{parent}'.\n  {reason}"
            );
            self.report_official(2417, name_span, message);
        }
    }

    /// The properties of an object type.
    fn members_of(&self, ty: TypeId) -> Vec<Property> {
        match self.types.get(ty) {
            Type::Object { properties, .. } => properties.clone(),
            _ => Vec::new(),
        }
    }

    /// The statics of class `id`, with the types their initializers and bodies gave.
    fn static_members(&self, id: u32) -> Vec<Property> {
        let mut statics = self.classes[id as usize].statics.clone();
        for own in &mut statics {
            let inferred = self.declared.inferred_members.get(&(id, true, own.name.clone())).copied();
            own.ty = inferred.unwrap_or(own.ty);
        }
        statics
    }

    /// The first member of `theirs` whose member of the same name in `mine` has a type that does not fit it.
    fn unfit_member(&mut self, mine: &[Property], theirs: &[Property]) -> Option<String> {
        let compared = |p: &&Property| {
            let made_up = crate::intern::is_signature_key(&p.name) || p.name == crate::inferred_members::CLASS;
            !made_up && !p.name.starts_with('#')
        };
        for their in theirs.iter().filter(compared) {
            let Some(my) = mine.iter().find(|p| p.name == their.name) else { continue };
            let (source, target) = (self.held_type(my), self.held_type(their));
            if !self.relations.assignable(&mut self.types, source, target) {
                return Some(their.name.clone());
            }
        }
        None
    }

    /// What reading a property gives: an optional one may be `undefined`.
    fn held_type(&mut self, property: &Property) -> TypeId {
        if property.optional {
            self.types.union(&[property.ty, crate::intern::well_known::UNDEFINED])
        } else {
            property.ty
        }
    }

    /// TS2416 at each instance member of `class` that `theirs` has with a type the member does not fit; whether
    /// there was one.
    fn mismatched_members(&mut self, class: &Class, mine: TypeId, theirs: TypeId, (id, base): (u32, &str)) -> bool {
        let name = self.classes[id as usize].name.clone();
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
            // Before its body is checked, what is known of the member is what is written, not what the base inferred.
            let known = self.declared.inferred_members.contains_key(&(id, false, member_name.clone()));
            let inferred = if known { self.inferred_member(instance, &member_name) } else { None };
            let (source, target) = (inferred.unwrap_or_else(|| self.held_type(own)), self.held_type(other));
            if !self.relations.assignable(&mut self.types, source, target) {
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
        let (mine, theirs) = (self.members_of(derived.instance), self.members_of(base_info.instance));
        let (class, parent) = (&derived.name, &base_info.name);
        if let Some(reason) = access_conflict((&mine, class), (&theirs, parent)) {
            let message = format!("Class '{class}' incorrectly extends base class '{parent}'.\n  {reason}");
            self.report_official(2415, name_span, message);
        }
    }
}

/// Why the members of `class` clash with those of `parent` by access, if they do.
fn access_conflict((mine, class): (&[Property], &str), (theirs, parent): (&[Property], &str)) -> Option<String> {
    // A `#name` is the class's own: a derived class's `#name` is another one.
    theirs.iter().filter(|p| !p.name.starts_with('#')).find_map(|their| {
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
    })
}
