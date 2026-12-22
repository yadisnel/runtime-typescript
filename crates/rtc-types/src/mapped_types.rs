//! Mapped types over the keys of a type (007 FR-001): `{ [P in keyof T]: X }` waits while `T` is a type parameter, and
//! gives a list for a list, each member of a union apart, and a primitive as it is.

use rtc_swc::ast::{Ident, TruePlusMinus, TsEntityName, TsMappedType, TsType, TsTypeOperatorOp, TsTypeParam};

use crate::binder::Checker;
use crate::intern::{Property, Type, TypeId, well_known};
use crate::tuples::TupleShape;
use crate::type_ops::modifier;

/// What the names under which a mapped type waits start with, which no program can spell as a type name. Then come its
/// `?` and `readonly` modifiers, a letter each. Its arguments are the type whose keys it goes through, the type
/// parameter that names each key, the type of each property and, when it goes through a type parameter, the one by which
/// that type names it.
pub(crate) const MAPPED: &str = "{in}";

/// The modifiers that a mapped type writes.
#[derive(Clone, Copy)]
struct Modifiers {
    optional: Option<TruePlusMinus>,
    readonly: Option<TruePlusMinus>,
}

impl Modifiers {
    /// The name a mapped type with them waits under.
    fn name(self) -> String {
        let letter = |modifier: Option<TruePlusMinus>| match modifier {
            None => '=',
            Some(TruePlusMinus::Minus) => '-',
            Some(TruePlusMinus::True | TruePlusMinus::Plus) => '+',
        };
        [letter(self.optional), letter(self.readonly)]
            .iter()
            .fold(MAPPED.to_owned(), |name, letter| format!("{name}{letter}"))
    }

    fn of_name(name: &str) -> Self {
        let mut written = name.trim_start_matches(MAPPED).chars().map(|letter| match letter {
            '-' => Some(TruePlusMinus::Minus),
            '+' => Some(TruePlusMinus::Plus),
            _ => None,
        });
        Self { optional: written.next().flatten(), readonly: written.next().flatten() }
    }
}

/// How messages write the mapped type that waits under `name`, from the texts of its arguments.
pub(crate) fn display(name: &str, args: &[String]) -> String {
    let Modifiers { optional, readonly } = Modifiers::of_name(name);
    let sign = |modifier| if matches!(modifier, Some(TruePlusMinus::Minus)) { "-" } else { "" };
    let readonly = if readonly.is_some() { format!("{}readonly ", sign(readonly)) } else { String::new() };
    let optional = if optional.is_some() { format!("{}?", sign(optional)) } else { String::new() };
    match args {
        [source, key, value, ..] => format!("{{ {readonly}[{key} in keyof {source}]{optional}: {value}; }}"),
        _ => name.to_owned(),
    }
}

impl Checker {
    /// `{ [P in keyof source]: X }`, when it is one that waits or goes through what a type parameter stands for: none
    /// when the keys are those of a type written there.
    pub(crate) fn mapped_over_keys(&mut self, mapped: &TsMappedType, source: TypeId) -> Option<TypeId> {
        let Some(TsType::TsTypeOperator(op)) = mapped.type_param.constraint.as_deref() else { return None };
        if op.op != TsTypeOperatorOp::KeyOf {
            return None;
        }
        let of_parameter = self.keys_parameter(&op.type_ann);
        let is_list = matches!(self.types.get(source), Type::Array { .. } | Type::Tuple { .. });
        if !self.types.waits(source) && (of_parameter.is_none() || !is_list) {
            return None;
        }
        self.push_scope();
        // The template names what it goes through by a parameter of its own, which each member of a union takes apart.
        let own = of_parameter.map(|name| {
            let own = TsTypeParam {
                span: name.span,
                name: name.clone(),
                is_in: false,
                is_out: false,
                is_const: false,
                constraint: None,
                default: None,
            };
            let id = self.type_param_id(&own);
            let known = match self.types.get(source) {
                Type::Param(param) => self.types.constraint(*param),
                _ => Some(source),
            };
            if let Some(known) = known {
                self.types.set_constraint(id, known);
            }
            let own = self.types.intern(Type::Param(id));
            self.declare_type(&name.sym, own);
            own
        });
        let key = self.type_param_id(&mapped.type_param);
        let keys = self.keyof(own.unwrap_or(source));
        self.types.set_constraint(key, keys);
        let named = self.types.intern(Type::Param(key));
        self.declare_type(&mapped.type_param.name.sym, named);
        let value = mapped.type_ann.as_deref().map_or(well_known::ERROR, |ty| self.resolve(ty));
        self.pop_scope();
        let modifiers = Modifiers { optional: mapped.optional, readonly: mapped.readonly };
        let args: Vec<TypeId> = [source, named, value].into_iter().chain(own).collect();
        Some(self.mapped_type(&modifiers.name(), &args))
    }

    /// The name of the type parameter that `ty` is; none for any other type.
    fn keys_parameter<'t>(&mut self, ty: &'t TsType) -> Option<&'t Ident> {
        let TsType::TsTypeRef(reference) = ty else { return None };
        let TsEntityName::Ident(name) = &reference.type_name else { return None };
        // An alias is worked out with its arguments in the place of its parameters.
        let of_alias = self.deferred_params.last().is_some_and(|names| names.iter().any(|param| **param == *name.sym));
        let is_parameter = of_alias || {
            let ty = self.resolve(ty);
            matches!(self.types.get(ty), Type::Param(_))
        };
        is_parameter.then_some(name)
    }

    /// The mapped type that waits under `name`, worked out if what it goes through is known.
    pub(crate) fn mapped_type(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        let [source, key, value, own @ ..] = args else { return well_known::ERROR };
        let opened = self.types.expand(*source);
        let Type::Param(key) = *self.types.get(*key) else { return well_known::ERROR };
        if [opened, *value].contains(&well_known::ERROR) {
            return well_known::ERROR;
        }
        if let Type::Union(members) = self.types.get(opened).clone() {
            let of = |member: TypeId| [&[member], &args[1..]].concat();
            let each: Vec<TypeId> = members.into_iter().map(|m| self.mapped_type(name, &of(m))).collect();
            return self.types.union(&each);
        }
        if self.types.waits(opened) {
            return self.types.intern(Type::Utility { name: name.to_owned(), args: args.to_vec() });
        }
        let own =
            own.first().and_then(|own| if let Type::Param(own) = self.types.get(*own) { Some(*own) } else { None });
        let at = |checker: &mut Self, named: TypeId| {
            let map: Vec<(u32, TypeId)> = own.map(|own| (own, opened)).into_iter().chain([(key, named)]).collect();
            let ty = checker.types.substitute(*value, &map);
            checker.settle(ty)
        };
        let modifiers = Modifiers::of_name(name);
        match self.types.get(opened).clone() {
            Type::Array { readonly, .. } => {
                let element = at(self, well_known::NUMBER);
                let element = self.with_modifier(element, modifiers.optional);
                self.types.intern(Type::Array { element, readonly: modifier(modifiers.readonly, readonly) })
            }
            Type::Tuple { elements, readonly, shape } => {
                let keys = (0..elements.len()).map(|i| self.types.intern(Type::StringLiteral(i.to_string())));
                let keys: Vec<TypeId> = keys.collect();
                let values = keys.into_iter().map(|key| at(self, key)).collect();
                self.mapped_tuple(values, (modifier(modifiers.readonly, readonly), shape), modifiers)
            }
            Type::Object { properties, .. } => self.mapped_object(properties, modifiers, at),
            Type::Unknown | Type::Class(_) | Type::NonPrimitive => well_known::ERROR,
            _ => *source,
        }
    }

    /// What is known of a mapped type that waits: over the keys of a type parameter that stands for a list, a list of
    /// what it gives for any of its positions.
    pub(crate) fn apparent_mapped(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        let [source, key, value, own @ ..] = args else { return well_known::ERROR };
        let Type::Param(param) = *self.types.get(*source) else { return well_known::ERROR };
        let known = self.types.constraint(param).map_or(well_known::UNKNOWN, |known| self.opened(known));
        let had = self.types.members(known).iter().try_fold(false, |had, member| match self.types.get(*member) {
            Type::Array { readonly, .. } | Type::Tuple { readonly, .. } => Some(had || *readonly),
            _ => None,
        });
        let Type::Param(key) = *self.types.get(*key) else { return well_known::ERROR };
        let Some(had) = had else { return well_known::ERROR };
        let mut map = vec![(key, well_known::NUMBER)];
        if let Some(Type::Param(own)) = own.first().map(|own| self.types.get(*own)) {
            map.push((*own, *source));
        }
        let element = self.types.substitute(*value, &map);
        let element = self.settle(element);
        let modifiers = Modifiers::of_name(name);
        let element = self.with_modifier(element, modifiers.optional);
        self.types.intern(Type::Array { element, readonly: modifier(modifiers.readonly, had) })
    }

    /// `ty`, a property or an element, with the `?` or the `-?` that a mapped type writes.
    fn with_modifier(&mut self, ty: TypeId, optional: Option<TruePlusMinus>) -> TypeId {
        match optional {
            Some(TruePlusMinus::True | TruePlusMinus::Plus) => self.types.union(&[ty, well_known::UNDEFINED]),
            Some(TruePlusMinus::Minus) => self.types.without_undefined(ty),
            None => ty,
        }
    }

    /// The tuple of `values`, what a mapped type gives for each element of a tuple of the shape `shape`.
    fn mapped_tuple(
        &mut self,
        values: Vec<TypeId>,
        (readonly, shape): (bool, TupleShape),
        modifiers: Modifiers,
    ) -> TypeId {
        let named = values.len() - usize::from(shape.rest);
        let optional = match modifiers.optional {
            Some(TruePlusMinus::True | TruePlusMinus::Plus) => named,
            Some(TruePlusMinus::Minus) => 0,
            None => shape.optional,
        };
        let mapped = values.into_iter().enumerate().map(|(place, value)| match modifiers.optional {
            _ if place >= named => value,
            None if place < named - optional => value,
            None => self.types.union(&[value, well_known::UNDEFINED]),
            written => self.with_modifier(value, written),
        });
        let mapped = mapped.collect();
        self.types.tuple(mapped, readonly, TupleShape { optional, ..shape })
    }

    /// The object with what `at` gives for the key of each of `properties`; the error type when it has keys that no
    /// literal names.
    fn mapped_object(
        &mut self,
        properties: Vec<Property>,
        modifiers: Modifiers,
        mut at: impl FnMut(&mut Self, TypeId) -> TypeId,
    ) -> TypeId {
        let mut mapped = Vec::new();
        for property in properties {
            if property.name == crate::inferred_members::CLASS {
                continue;
            }
            if crate::intern::is_signature_key(&property.name) {
                return well_known::ERROR;
            }
            let key = self.types.intern(Type::StringLiteral(property.name.clone()));
            let ty = at(self, key);
            let ty = self.with_modifier(ty, modifiers.optional.filter(|m| *m == TruePlusMinus::Minus));
            let optional = modifier(modifiers.optional, property.optional);
            let readonly = modifier(modifiers.readonly, property.readonly);
            mapped.push(Property { optional, readonly, ..Property::new(property.name, ty) });
        }
        let object = self.types.object(mapped, Vec::new());
        self.declared.mapped_objects.insert(object);
        object
    }
}
