//! Classes that extend a global of the library (007 FR-001, FR-008): `class Cache<K, V> extends Map<K, V>`. The library
//! declares such a global as a variable whose type has construct signatures; as the base of a class it is a class of its
//! own: its instances are what those signatures give, its statics the other members of the variable's type, and its
//! constructor all the signatures that take the type arguments of the `extends` clause.

use rtc_swc::ast::{Class, Expr, NewExpr};
use rtc_swc::common::{DUMMY_SP, Spanned};

use crate::binder::Checker;
use crate::intern::{Interner, Property, Signature, Type, TypeId, well_known};
use crate::library::LIBRARY_FILE;

/// The members of the library's abstract classes that a class which extends them must give.
const ABSTRACT_MEMBERS: [(&str, &str); 1] = [("Iterator", "next")];

/// The static member that holds the methods of a class.
const PROTOTYPE: &str = "prototype";

impl Checker {
    /// What `new` gives with the construct signatures `construct`. The first one of `Map` gives a `Map<any, any>`, which
    /// TypeScript takes wherever a map goes; here the place where the map goes gives it its types, since a value has one
    /// layout, and `any` stays for what the place does not tell.
    pub(crate) fn construct_call(&mut self, new: &NewExpr, construct: TypeId) -> TypeId {
        let args = new.args.as_deref().unwrap_or_default();
        let told = self.call_expected.is_some() && new.type_args.is_none() && args.is_empty();
        let Some(construct) = self.untyped_construct(construct).filter(|_| told) else {
            return self.call_type(new.span, &new.callee, construct, args);
        };
        let Type::Object { calls, .. } = self.types.get(construct) else { return well_known::ERROR };
        let mut open: Vec<u32> = calls.iter().flat_map(|call| call.type_params.iter().copied()).collect();
        open.retain(|param| self.types.type_default(*param).is_none());
        self.set_defaults(&open, Some(well_known::ERROR));
        let ty = self.call_type(new.span, &new.callee, construct, args);
        self.set_defaults(&open, None);
        ty
    }

    /// The generic signatures of `construct`, when the first one takes nothing and gives a type of `any`s.
    fn untyped_construct(&mut self, construct: TypeId) -> Option<TypeId> {
        let Type::Object { calls, .. } = self.types.get(construct) else { return None };
        let (first, others) = calls.split_first()?;
        let (_, given) = self.types.reference_of(first.ret)?;
        let is_untyped = first.params.is_empty() && given.iter().all(|ty| *ty == well_known::ERROR);
        let generic: Vec<Signature> = others.iter().filter(|call| !call.type_params.is_empty()).cloned().collect();
        let applies = is_untyped && !given.is_empty() && !generic.is_empty();
        applies.then(|| self.types.intern(Type::Object { properties: Vec::new(), calls: generic }))
    }

    fn set_defaults(&mut self, params: &[u32], default: Option<TypeId>) {
        for param in params {
            match default {
                Some(default) => self.types.set_type_default(*param, default),
                None => self.types.forget_type_default(*param),
            }
        }
    }

    /// The class a global of the library makes as a base, built on first use; `None` for a name the library does not
    /// declare as a value that `new` takes.
    pub(crate) fn library_base(&mut self, name: &str) -> Option<u32> {
        if let Some(id) = self.declared.library_bases.get(name) {
            return Some(*id);
        }
        if self.lookup(name).is_some() {
            return None;
        }
        let value = self.library_value(name)?;
        let made = self.construct_signatures(value)?;
        let Type::Object { calls, .. } = self.types.get(made).clone() else { return None };
        let instance = calls.first()?.ret;
        let params = self.parameters_of(instance);
        let args: Vec<TypeId> = params.iter().map(|param| self.types.intern(Type::Param(*param))).collect();
        let instance = match *self.types.get(instance) {
            Type::Instance { generic, .. } => self.types.intern(Type::Instance { generic, args }),
            Type::Array { readonly, .. } => self.types.intern(Type::Array { element: *args.first()?, readonly }),
            _ => instance,
        };
        let opened = self.types.expand(instance);
        if let Type::Instance { generic, args } = self.types.get(instance).clone() {
            self.keep_this(generic, &args, opened);
        }
        let instance = opened;
        let instance = self.array_as_object(instance);
        let id = self.new_class(name, LIBRARY_FILE, DUMMY_SP);
        self.declared.library_bases.insert(name.to_owned(), id);
        self.describe_library_base(
            id,
            (value, calls),
            Signature { type_params: params, ..Signature::new(Vec::new(), instance) },
        );
        Some(id)
    }

    /// Fills the entry of class `id`, the global of type `value` that the signatures `overloads` construct.
    fn describe_library_base(&mut self, id: u32, (value, overloads): (TypeId, Vec<Signature>), construct: Signature) {
        let value = self.types.expand(value);
        let statics = self.types.declared_properties(value);
        let is_abstract = statics.iter().any(|p| p.name == crate::intern::ABSTRACT_CONSTRUCT_KEY);
        let is_method =
            |types: &Interner, p: &Property| matches!(types.get(p.ty), Type::Object { calls, .. } if !calls.is_empty());
        let members = self.types.declared_properties(construct.ret);
        let methods = members.iter().filter(|p| is_method(&self.types, p)).map(|p| p.name.clone()).collect();
        let info = &mut self.classes[id as usize];
        info.library = Some(info.name.clone());
        info.instance = construct.ret;
        info.statics =
            statics.into_iter().filter(|p| !crate::intern::is_signature_key(&p.name) && p.name != PROTOTYPE).collect();
        info.construct = construct;
        info.overloads = overloads;
        info.is_abstract = is_abstract;
        info.prototype_members = methods;
        let name = &info.name;
        info.abstract_members = ABSTRACT_MEMBERS
            .iter()
            .filter(|(class, _)| class == name)
            .map(|(_, member)| (*member).to_owned())
            .collect();
        self.record_class_shape(id);
    }

    /// The type parameters of the generic type `instance` is made of.
    fn parameters_of(&mut self, instance: TypeId) -> Vec<u32> {
        match *self.types.get(instance) {
            Type::Instance { generic, .. } => self.types.generic_params(generic),
            Type::Array { .. } => self.library_generic_type("Array").map(|(params, _)| params).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The construct signatures of class `base` of the library that take the type arguments `class` gives it, with them
    /// in place.
    pub(crate) fn library_constructs(&mut self, class: &Class, base: u32) -> Vec<Signature> {
        let given: Vec<TypeId> =
            class.super_type_params.iter().flat_map(|a| &a.params).map(|ty| self.resolve(ty)).collect();
        let overloads = self.classes[base as usize].overloads.clone();
        let mut constructs = Vec::new();
        for signature in overloads {
            let params = &signature.type_params;
            let fits = given.len() <= params.len()
                && params[given.len()..].iter().all(|param| self.types.type_default(*param).is_some());
            if fits {
                let map = self.argument_map(&given, params);
                let plain = Signature { type_params: Vec::new(), ..signature };
                constructs.push(self.types.substitute_signature(&plain, &map));
            }
        }
        constructs
    }

    /// What the first of `constructs` gives each type parameter of the global it makes an instance of.
    pub(crate) fn library_arguments(&mut self, constructs: &[Signature]) -> Vec<(u32, TypeId)> {
        let Some(instance) = constructs.first().map(|signature| signature.ret) else { return Vec::new() };
        let params = self.parameters_of(instance);
        let args = match self.types.get(instance) {
            Type::Instance { args, .. } => args.clone(),
            Type::Array { element, .. } => vec![*element],
            _ => Vec::new(),
        };
        params.into_iter().zip(args).collect()
    }

    /// The base of a class that extends `parent`, a value of type `ty`: TS2507 for a value `new` does not take, and
    /// TS2508 for a global of the library none of whose constructors takes the type arguments given.
    pub(crate) fn check_base_value(&mut self, id: u32, parent: &Expr, ty: TypeId) {
        let ty = self.types.expand(ty);
        if self.classes[id as usize].base.is_some() || self.construct_signatures(ty).is_some() {
            let global = match parent {
                Expr::Ident(name) if self.classes[id as usize].base.is_none() => self.library_base(&name.sym),
                _ => None,
            };
            if global.is_some() {
                let message = "No base constructor has the specified number of type arguments.";
                self.report_official(2508, parent.span(), message.to_owned());
            }
            return;
        }
        let known = matches!(self.types.get(ty), Type::Object { .. } | Type::Undefined) || self.is_primitive(ty);
        if known && ty != well_known::NULL {
            let shown = self.types.display(ty);
            self.report_official(2507, parent.span(), format!("Type '{shown}' is not a constructor function type."));
        }
    }

    /// The `prototype` of class `id` and the one its base `base` declares, when that is a global of the library.
    pub(crate) fn library_prototypes(&mut self, id: u32, base: u32) -> Option<(Property, Property)> {
        let global = self.classes[base as usize].library.clone()?;
        let value = self.library_value(&global)?;
        let value = self.types.expand(value);
        let theirs = self.own_property(value, PROTOTYPE)?;
        Some((Property::new(PROTOTYPE, self.classes[id as usize].instance), Property::new(PROTOTYPE, theirs)))
    }

    /// Whether `name` is a field that class `id`, or one it extends, defines on its instances.
    pub(crate) fn is_class_field(&self, id: u32, name: &str) -> bool {
        std::iter::successors(Some(id), |id| self.classes[*id as usize].base)
            .take(self.classes.len())
            .any(|id| self.classes[id as usize].own_fields.iter().any(|field| field == name))
    }
}
