//! Mapped types: `{ [P in K]: X }` is an object with a property for each key of `K`. One over `keyof T`
//! keeps the modifiers of the properties of `T`, which `?`, `-?`, `readonly` and `-readonly` change; when `T` is a type
//! parameter it gives a list for a list, each member of a union apart, and a primitive as it is. While its keys are
//! those of a type parameter it waits (`waiting_places.rs`).

use rtc_swc::ast::{ObjectLit, Prop, PropOrSpread, TruePlusMinus, TsMappedType, TsType, TsTypeOperatorOp};

use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::indexed_types::{Bounds, INDEXED};
use crate::intern::{Interner, Property, Type, TypeId, is_index_key, well_known};
use crate::mapped_relations::Template;
use crate::tuples::TupleShape;
use crate::type_ops::{KEYOF, modifier};

/// The type of which a mapped type goes through the keys, `T` in `keyof T`.
struct Source {
    ty: TypeId,
    /// Its name when it is a type parameter alone.
    name: Option<String>,
}

impl Checker {
    /// `{ [P in K]: X }`.
    pub(crate) fn mapped(&mut self, mapped: &TsMappedType) -> TypeId {
        let source = self.mapped_source(mapped);
        if let Some(source) = &source {
            if source.ty == well_known::ERROR {
                self.check_mapped_template(mapped, well_known::ERROR);
                return well_known::ERROR;
            }
            if self.types.waits(source.ty) {
                return self.waiting_mapped(mapped);
            }
            if let Some(name) = &source.name
                && let Some(ty) = self.mapped_apart(mapped, source.ty, name)
            {
                return ty;
            }
        }
        let Some(source) = source else {
            let keys = mapped.type_param.constraint.as_deref().map_or(well_known::ERROR, |keys| self.resolve(keys));
            if keys == well_known::ERROR {
                self.check_mapped_template(mapped, keys);
                return well_known::ERROR;
            }
            if self.types.waits(keys) {
                return self.record_of(mapped, keys).unwrap_or_else(|| self.waiting_mapped(mapped));
            }
            if mapped.name_type.is_none() {
                self.note_open_record(keys, mapped.span);
            }
            self.check_known_template(mapped, keys);
            let keys = self.types.members_in_order(keys).into_iter().map(|key| (key, None)).collect();
            return self.mapped_object(mapped, keys);
        };
        let known = self.keyof(source.ty);
        self.check_known_template(mapped, known);
        let keys = self.mapped_keys(source.ty);
        self.mapped_object(mapped, keys)
    }

    /// What `{ [P in keyof T]: X }` goes through, with nothing said of a type that is worked out.
    fn mapped_source(&mut self, mapped: &TsMappedType) -> Option<Source> {
        let Some(TsType::TsTypeOperator(op)) = mapped.type_param.constraint.as_deref() else { return None };
        if op.op != TsTypeOperatorOp::KeyOf {
            return None;
        }
        let name = self.parameter_name(&op.type_ann);
        let ty = self.resolve(&op.type_ann);
        let ty = self.opened(ty);
        let ty = self.types.expand(ty);
        Some(Source { ty: self.put_together(ty), name })
    }

    /// A mapped type that waits, whose template is read for its errors where it is declared.
    fn waiting_mapped(&mut self, mapped: &TsMappedType) -> TypeId {
        if !self.reads_again() {
            let keys = mapped.type_param.constraint.as_deref().map_or(well_known::ERROR, |keys| self.resolve(keys));
            self.check_mapped_template(mapped, keys);
        }
        self.waiting_here(&TsType::TsMappedType(mapped.clone()))
    }

    /// A mapped type over the keys of the type parameter `name`, which stands for `source`: a list, a union or a
    /// primitive. None for an object.
    fn mapped_apart(&mut self, mapped: &TsMappedType, source: TypeId, name: &str) -> Option<TypeId> {
        match self.types.get(source).clone() {
            Type::Union(members) => {
                let each: Vec<TypeId> = members
                    .into_iter()
                    .map(|member| self.with_named_type(name, member, |c| c.mapped(mapped)))
                    .collect();
                Some(self.types.union(&each))
            }
            Type::Array { readonly, .. } if mapped.name_type.is_none() => {
                let element = self.template_at(mapped, well_known::NUMBER);
                let element = self.with_modifier(element, mapped.optional);
                Some(self.types.intern(Type::Array { element, readonly: modifier(mapped.readonly, readonly) }))
            }
            Type::Tuple { elements, readonly, shape } if mapped.name_type.is_none() => {
                let keys = (0..elements.len()).map(|i| self.types.intern(Type::StringLiteral(i.to_string())));
                let keys: Vec<TypeId> = keys.collect();
                let values = keys.into_iter().map(|key| self.template_at(mapped, key)).collect();
                let readonly = modifier(mapped.readonly, readonly);
                Some(self.mapped_tuple(values, (readonly, shape), (mapped, name)))
            }
            Type::Object { .. } | Type::Unknown | Type::NonPrimitive | Type::Class(_) => None,
            _ => Some(source),
        }
    }

    /// The template of a mapped type for `key`.
    fn template_at(&mut self, mapped: &TsMappedType, key: TypeId) -> TypeId {
        let Some(template) = mapped.type_ann.as_deref() else { return well_known::ERROR };
        self.with_named_type(&mapped.type_param.name.sym, key, |c| c.resolve(template))
    }

    /// The keys of `source` with the properties they name.
    fn mapped_keys(&mut self, source: TypeId) -> Vec<(TypeId, Option<Property>)> {
        let mut keys = Vec::new();
        for property in self.types.declared_properties(source) {
            let key = match property.name.as_str() {
                name if is_index_key(name) => match Interner::index_type(name) {
                    Some(index) => index,
                    None => continue,
                },
                name if crate::intern::is_signature_key(name) => continue,
                _ if property.access != crate::intern::Access::Public => continue,
                _ => self.types.key_of(&property),
            };
            keys.push((key, Some(property)));
        }
        keys
    }

    /// The object with what the template gives for each of `keys`, under the name that `as` gives the key.
    fn mapped_object(&mut self, mapped: &TsMappedType, keys: Vec<(TypeId, Option<Property>)>) -> TypeId {
        let mut places: Vec<(Property, Vec<TypeId>, Option<Property>)> = Vec::new();
        for (key, original) in keys {
            let named = match mapped.name_type.as_deref() {
                Some(name) => self.with_named_type(&mapped.type_param.name.sym, key, |c| c.resolve(name)),
                None => key,
            };
            if named == well_known::ERROR {
                return well_known::ERROR;
            }
            for member in self.types.members(named) {
                let Some(name) = self.types.index_key(member).or_else(|| self.literal_name(member)) else { continue };
                if let Some((_, keys, _)) = places.iter_mut().find(|(known, ..)| known.name == name) {
                    keys.push(key);
                } else {
                    let own = self.types.key_beside_text(member);
                    let place = Property { key: own, ..Property::new(name, well_known::ERROR) };
                    places.push((place, vec![key], original.clone()));
                }
            }
        }
        let mut properties: Vec<Property> = Vec::new();
        for (place, keys, original) in places {
            // Keys with one name (`as`, two enums with a member of the same value) give what the template is for any.
            let key = self.types.union(&keys);
            let ty = self.template_at(mapped, key);
            let ty = self.with_modifier(ty, mapped.optional.filter(|m| *m == TruePlusMinus::Minus));
            let was = |is: fn(&Property) -> bool| original.as_ref().is_some_and(is);
            let optional = modifier(mapped.optional, was(|p| p.optional)) && !is_index_key(&place.name);
            let readonly = modifier(mapped.readonly, was(|p| p.readonly));
            properties.push(Property { ty, optional, readonly, ..place });
        }
        let object = self.types.object(properties, Vec::new());
        self.declared.mapped_objects.insert(object);
        object
    }

    /// `{ [P in K]: V }` over a type parameter `K` is `Record<K, V>` when `V` does not name `P`.
    fn record_of(&mut self, mapped: &TsMappedType, keys: TypeId) -> Option<TypeId> {
        let is_parameter = matches!(self.types.get(keys), Type::Param(_));
        let plain = mapped.optional.is_none() && mapped.readonly.is_none() && mapped.name_type.is_none();
        let template = mapped.type_ann.as_deref().filter(|_| is_parameter && plain)?;
        if crate::waiting_places::names_in(&[template]).iter().any(|name| *name == *mapped.type_param.name.sym) {
            return None;
        }
        let value = self.resolve(template);
        Some(self.utility("Record", &[keys, value]))
    }

    /// What is known of a mapped type that waits. Over the keys of a type parameter that stands for a list, a list of what
    /// it gives for any of its positions; otherwise, an object with the properties known of what it goes through.
    pub(crate) fn mapped_read(&mut self, mapped: &TsMappedType) -> TypeId {
        let Some(source) = self.mapped_source(mapped) else {
            let keys = mapped.type_param.constraint.as_deref().map_or(well_known::ERROR, |keys| self.resolve(keys));
            let mut known = Vec::new();
            for key in self.types.members(keys) {
                match self.types.get(key).clone() {
                    Type::Param(_) => {}
                    Type::Utility { name, args } if name == KEYOF => {
                        let object = self.constraint_of(args[0]);
                        let keys = self.mapped_keys(object);
                        known.extend(keys.into_iter().map(|(key, _)| (key, None)));
                    }
                    // Some of the keys of a conditional type may be known, as `Exclude<keyof T, "a">` has those of the
                    // constraint of `T` but one.
                    Type::Utility { name, .. } if name != INDEXED => {
                        let least = self.least_keys(key);
                        let least = self.types.members(least).into_iter().filter(|key| !self.types.waits(*key));
                        known.extend(least.map(|key| (key, None)));
                    }
                    _ if self.types.waits(key) || key == well_known::ERROR => return well_known::ERROR,
                    _ => known.push((key, None)),
                }
            }
            return self.mapped_object(mapped, known);
        };
        let known = self.constraint_of(source.ty);
        let known = self.opened(known);
        let lists = self.types.members(known).iter().try_fold(false, |had, member| match self.types.get(*member) {
            Type::Array { readonly, .. } | Type::Tuple { readonly, .. } => Some(had || *readonly),
            _ => None,
        });
        if let (Some(had), true, None) = (lists, source.name.is_some(), &mapped.name_type) {
            let element = self.template_at(mapped, well_known::NUMBER);
            let element = self.with_modifier(element, mapped.optional);
            return self.types.intern(Type::Array { element, readonly: modifier(mapped.readonly, had) });
        }
        match self.types.get(known) {
            Type::Object { .. } | Type::Unknown | Type::NonPrimitive => {
                let keys = self.mapped_keys(known);
                self.mapped_object(mapped, keys)
            }
            _ => well_known::ERROR,
        }
    }

    /// What a mapped type that waits under `name` gives for any of its keys, for the relations and inference.
    pub(crate) fn mapped_template(&mut self, mapped: &TsMappedType, name: &str) -> Option<Template> {
        let source = self.mapped_source(mapped);
        let keys = self.resolve(mapped.type_param.constraint.as_deref()?);
        let key = self.type_param_id(&mapped.type_param);
        self.types.set_constraint(key, keys);
        let named = self.types.intern(Type::Param(key));
        let value = self.template_at(mapped, named);
        let of_key = mapped.name_type.as_deref();
        let name_given =
            of_key.map(|name| self.with_named_type(&mapped.type_param.name.sym, named, |c| c.resolve(name)));
        let own = source.as_ref().map(|source| source.ty).map(|object| self.indexed_type(object, named));
        let position = source.as_ref().and_then(|s| s.name.as_deref()).and_then(|of| self.name_position(name, of));
        Some(Template {
            source: source.map(|source| source.ty),
            position,
            keys,
            key,
            name: name_given,
            value,
            own,
            optional: matches!(mapped.optional, Some(TruePlusMinus::True | TruePlusMinus::Plus)),
            required: mapped.optional == Some(TruePlusMinus::Minus),
        })
    }

    /// What a mapped type that waits gives for `index`, one of its keys: its template with that key.
    pub(crate) fn mapped_at(&mut self, object: TypeId, index: TypeId) -> Option<TypeId> {
        let template = self.types.template(object)?.clone();
        let keys = self.keyof(object);
        if !self.assignable(index, keys) {
            return None;
        }
        if let Some(name) = template.name {
            let key = self.types.intern(Type::Param(template.key));
            if !self.assignable(name, key) {
                // The key that gave the property another name is not known.
                let ty = self.types.intern(Type::Utility { name: INDEXED.to_owned(), args: vec![object, index] });
                self.types.set_bounds(ty, Bounds { read: well_known::UNKNOWN, write: well_known::NEVER });
                return Some(ty);
            }
        }
        let ty = self.types.substitute(template.value, &[(template.key, index)]);
        let ty = self.settle(ty);
        Some(if template.optional { self.types.union(&[ty, well_known::UNDEFINED]) } else { ty })
    }

    /// The first property written in `object` that `target`, a mapped type that waits, does not have whatever it waits for,
    /// when it has some.
    pub(crate) fn mapped_excess(&mut self, object: &ObjectLit, target: TypeId) -> Option<(String, Span)> {
        self.types.template(target)?;
        let known = self.read_as(target);
        if !matches!(self.types.get(known), Type::Object { properties, .. } if !properties.is_empty()) {
            return None;
        }
        object.props.iter().find_map(|prop| {
            let (name, key) = match prop {
                PropOrSpread::Prop(prop) => match prop.as_ref() {
                    Prop::KeyValue(pair) => (crate::classes::prop_name(&pair.key)?, pair.key.span()),
                    Prop::Shorthand(name) => (name.sym.to_string(), name.span),
                    _ => return None,
                },
                PropOrSpread::Spread(_) => return None,
            };
            self.property(known, &name).is_none().then_some((name, key))
        })
    }

    /// `ty`, a property or an element, with the `?` or the `-?` that a mapped type writes.
    fn with_modifier(&mut self, ty: TypeId, optional: Option<TruePlusMinus>) -> TypeId {
        match optional {
            Some(TruePlusMinus::True | TruePlusMinus::Plus) => self.types.union(&[ty, well_known::UNDEFINED]),
            Some(TruePlusMinus::Minus) => self.types.without_undefined(ty),
            None => ty,
        }
    }

    /// The tuple of `values`, what the mapped type `mapped` over the keys of `name` gives for each element of a tuple of
    /// the shape `shape`.
    fn mapped_tuple(
        &mut self,
        mut values: Vec<TypeId>,
        (readonly, shape): (bool, TupleShape),
        (mapped, name): (&TsMappedType, &str),
    ) -> TypeId {
        let named = values.len() - usize::from(shape.rest);
        let written = mapped.optional;
        let is_partial = matches!(written, Some(TruePlusMinus::True | TruePlusMinus::Plus));
        let optional = match written {
            Some(TruePlusMinus::True | TruePlusMinus::Plus) => named,
            Some(TruePlusMinus::Minus) => 0,
            None => shape.optional,
        };
        for (place, value) in values.iter_mut().enumerate().take(named) {
            *value = match written {
                None if place < named - optional => *value,
                None => self.types.union(&[*value, well_known::UNDEFINED]),
                written => self.with_modifier(*value, written),
            };
        }
        if is_partial && shape.rest {
            values[named] = self.types.union(&[values[named], well_known::UNDEFINED]);
        }
        let Some(ending) = shape.ending.filter(|_| !is_partial) else {
            let shape = TupleShape { ending: None, ..shape };
            return self.types.tuple(values, readonly, TupleShape { optional, ..shape });
        };
        let ending = self.with_named_type(name, ending.types, |c| c.mapped(mapped));
        let Type::Tuple { elements, .. } = self.types.get(ending).clone() else { return well_known::ERROR };
        values.truncate(named);
        self.types.tuple_with_ending((values, readonly), TupleShape { optional, ..shape }, elements)
    }

    /// What `source`, given for the mapped type `target` that waits under `name` with the types `args`, tells of `params`:
    /// each of its properties tells what the type gone through has there.
    pub(crate) fn infer_through_mapped(
        &mut self,
        (target, name, args): (TypeId, &str, &[TypeId]),
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        let Some(template) = self.types.template(target).filter(|t| t.name.is_none()).cloned() else { return };
        let open = |checker: &Self, ty: TypeId| match checker.types.get(ty) {
            Type::Param(param) if params.contains(param) => Some(*param),
            _ => None,
        };
        let properties = self.mapped_keys(source);
        if template.source.is_none()
            && let Some(keys) = open(self, template.keys)
            && !properties.is_empty()
        {
            let names: Vec<TypeId> = properties.iter().map(|(key, _)| *key).collect();
            let names = self.types.union(&names);
            self.add_told(vec![(keys, names)], map);
            let types: Vec<TypeId> = properties.into_iter().filter_map(|(_, p)| Some(p?.ty)).collect();
            let types = self.types.union(&types);
            self.infer(template.value, types, params, map);
            return;
        }
        let (Some(position), Some(of)) = (template.position, template.source.and_then(|ty| open(self, ty))) else {
            return;
        };
        let inside = Inside { name, args, position, stands: self.types.bare_param(template.key) };
        let undone = |optional: bool| optional && !template.optional;
        let whole = match self.types.get(source).clone() {
            Type::Array { element, readonly } => {
                let element = self.reversed(&inside, None, element);
                self.types.intern(Type::Array { element, readonly })
            }
            Type::Tuple { elements, readonly, shape } => {
                let ending = self.types.ending(shape).into_iter().map(|ty| self.reversed(&inside, None, ty)).collect();
                let ending = self.types.tuple(ending, false, TupleShape::default());
                let elements = elements.into_iter().map(|element| self.reversed(&inside, None, element)).collect();
                self.types.intern(Type::Tuple { elements, readonly, shape: shape.with_ending(|_| ending) })
            }
            Type::Object { .. } => {
                let mut found = Vec::new();
                for (key, property) in properties {
                    let Some(property) = property else { continue };
                    let ty = self.reversed(&inside, Some((key, &property.name)), property.ty);
                    let bare = Property::new(property.name, ty);
                    found.push(Property { optional: undone(property.optional), key: property.key, ..bare });
                }
                self.types.object(found, Vec::new())
            }
            _ => source,
        };
        self.add_told(vec![(of, whole)], map);
    }

    /// Adds what a mapped type told of type parameters that nothing else has told of.
    pub(crate) fn add_told(&mut self, told: Vec<(u32, TypeId)>, map: &mut Vec<(u32, TypeId)>) {
        for (param, ty) in told {
            if map.iter().all(|(known, _)| *known != param) {
                map.push((param, ty));
                self.declared.told_by_mapped.push(param);
            }
        }
    }

    /// What the type gone through has at `key`, or at any position of a list without one, for the template to give `given`
    /// there; `unknown` when the template tells nothing of it.
    fn reversed(&mut self, inside: &Inside<'_>, key: Option<(TypeId, &str)>, given: TypeId) -> TypeId {
        let source = match key {
            Some((_, name)) => self.types.object(vec![Property::new(name, inside.stands)], Vec::new()),
            None => self.types.intern(Type::Array { element: inside.stands, readonly: false }),
        };
        let mut args = inside.args.to_vec();
        args[inside.position] = source;
        let key = key.map_or(well_known::NUMBER, |(key, _)| key);
        let template = self.at_place(inside.name, &args, |checker, written| match written {
            TsType::TsMappedType(mapped) => checker.template_at(mapped, key),
            _ => well_known::ERROR,
        });
        let Type::Param(stands) = *self.types.get(inside.stands) else { return well_known::UNKNOWN };
        let mut told = Vec::new();
        self.infer(template.unwrap_or(well_known::ERROR), given, &[stands], &mut told);
        let told: Vec<TypeId> = told.into_iter().filter(|(param, _)| *param == stands).map(|(_, ty)| ty).collect();
        if told.is_empty() { well_known::UNKNOWN } else { self.types.union(&told) }
    }
}

/// A mapped type that inference reads backwards: the name it waits under, the types of the names it reads, which of them
/// is the type it goes through, and the type parameter that stands for one of the properties of that type.
struct Inside<'a> {
    name: &'a str,
    args: &'a [TypeId],
    position: usize,
    stands: TypeId,
}
