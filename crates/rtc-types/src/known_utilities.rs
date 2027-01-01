//! The type operators and the utility types that say something of types already known, worked out from the types alone.
//! The checker uses them while it reads a program, and the passes after it for what an instantiation gives types to: the
//! `T[K]` of a generic body has no type of its own until then.

use std::collections::HashMap;

use crate::indexed_types::INDEXED;
use crate::intern::{
    Interner, NUMBER_INDEX_KEY, Property, STRING_INDEX_KEY, Signature, Type, TypeId, is_signature_key, well_known,
};
use crate::relate::Relations;
use crate::type_ops::KEYOF;
use crate::waiting_places::waits_at_place;

impl Interner {
    /// `ty` with the utility types and the operators whose parts are known replaced by what they give, inside other
    /// types too. One that still waits for a type parameter stays.
    pub fn worked_out(&mut self, ty: TypeId) -> TypeId {
        if self.mentions_utility(ty) { self.work_out(ty, &mut HashMap::new()) } else { ty }
    }

    /// Whether `ty` is `T[K]` of types that are known and `T` has no property `K`: what it is in the code of a method for
    /// the calls of another object.
    #[must_use]
    pub fn is_of_no_property(&self, ty: TypeId) -> bool {
        matches!(self.get(ty), Type::Utility { name, args } if name == INDEXED && !args.iter().any(|arg| self.mentions_param(*arg)))
    }

    /// [`Interner::worked_out`] for the types of a signature.
    pub fn worked_out_signature(&mut self, mut signature: Signature) -> Signature {
        for param in &mut signature.params {
            param.ty = self.worked_out(param.ty);
        }
        signature.ret = self.worked_out(signature.ret);
        signature.this = signature.this.map(|this| self.worked_out(this));
        signature
    }

    /// `done` has the types met so far: a recursive one stays as it is inside itself.
    fn work_out(&mut self, ty: TypeId, done: &mut HashMap<TypeId, TypeId>) -> TypeId {
        if let Some(known) = done.get(&ty) {
            return *known;
        }
        done.insert(ty, ty);
        let result = match self.get(ty).clone() {
            Type::Utility { name, args } => {
                let args = self.work_out_all(args, done);
                self.operator(&name, &args).unwrap_or_else(|| self.intern(Type::Utility { name, args }))
            }
            Type::Union(_) => {
                let members = self.members_in_order(ty);
                let members = self.work_out_all(members, done);
                self.union_in_order(&members)
            }
            Type::Intersection(members) => {
                let members = self.work_out_all(members, done);
                self.intersect(&members)
            }
            Type::Array { element, readonly } => {
                let element = self.work_out(element, done);
                self.intern(Type::Array { element, readonly })
            }
            Type::Tuple { elements, readonly, shape } => {
                let elements = self.work_out_all(elements, done);
                let shape = shape.with_ending(|types| self.work_out(types, done));
                self.intern(Type::Tuple { elements, readonly, shape })
            }
            Type::Instance { generic, args } => {
                let args = self.work_out_all(args, done);
                self.intern(Type::Instance { generic, args })
            }
            Type::Object { properties, calls } => {
                let properties =
                    properties.into_iter().map(|p| Property { ty: self.work_out(p.ty, done), ..p }).collect();
                let calls = calls.into_iter().map(|call| self.work_out_signature(call, done)).collect();
                let object = self.object_like(ty, Type::Object { properties, calls });
                self.carry_worked_out(ty, object, &mut |types, argument| types.work_out(argument, done));
                object
            }
            _ => ty,
        };
        done.insert(ty, result);
        result
    }

    fn work_out_all(&mut self, types: Vec<TypeId>, done: &mut HashMap<TypeId, TypeId>) -> Vec<TypeId> {
        types.into_iter().map(|ty| self.work_out(ty, done)).collect()
    }

    fn work_out_signature(&mut self, mut signature: Signature, done: &mut HashMap<TypeId, TypeId>) -> Signature {
        for param in &mut signature.params {
            param.ty = self.work_out(param.ty, done);
        }
        signature.ret = self.work_out(signature.ret, done);
        signature.this = signature.this.map(|this| self.work_out(this, done));
        signature
    }

    /// What the operator or the utility type `name` gives of `args`; nothing while one of them waits.
    fn operator(&mut self, name: &str, args: &[TypeId]) -> Option<TypeId> {
        if args.iter().any(|arg| self.mentions_param(*arg)) {
            return None;
        }
        if waits_at_place(name) {
            return self.read_place(name, args);
        }
        let args: Vec<TypeId> = args.iter().map(|arg| self.expand(*arg)).collect();
        match (name, args.as_slice()) {
            (INDEXED, [object, index]) => self.known_indexed_type(*object, *index),
            (KEYOF, [object]) => Some(self.known_keys(*object)),
            ("Exclude" | "Extract", [ty, other]) => {
                let mut relations = Relations::default();
                let members = self.members(*ty).into_iter();
                let fits = |m: &TypeId| relations.would_fit(self, *m, *other) == (name == "Extract");
                let kept: Vec<TypeId> = members.filter(fits).collect();
                Some(self.union(&kept))
            }
            ("Awaited", [ty]) => Some(self.settled(*ty)),
            _ => self.known_utility(name, &args),
        }
    }

    /// The type of the properties of `object` that `index` names.
    fn known_indexed_type(&mut self, object: TypeId, index: TypeId) -> Option<TypeId> {
        let mut found = Vec::new();
        for member in self.members_in_order(object) {
            for key in self.members_in_order(index) {
                found.push(self.known_property(member, key)?);
            }
        }
        Some(self.union_in_order(&found))
    }

    fn known_property(&mut self, object: TypeId, key: TypeId) -> Option<TypeId> {
        let object = self.whole(object);
        let name = self.literal_name(key);
        match self.get(object).clone() {
            Type::Array { element, .. } if matches!(self.get(key), Type::Number | Type::NumberLiteral(_)) => {
                Some(element)
            }
            Type::Tuple { elements, .. } if key == well_known::NUMBER => Some(self.union_in_order(&elements)),
            Type::Tuple { elements, shape, .. } => {
                let at = shape.position(elements.len(), name?.parse().ok()?)?;
                Some(elements[at])
            }
            Type::Object { properties, .. } => {
                let index = if key == well_known::NUMBER { NUMBER_INDEX_KEY } else { STRING_INDEX_KEY };
                let own = properties.iter().find(|p| Some(&p.name) == name.as_ref());
                let taken = name.as_ref().and_then(|name| self.index_for(&properties, name));
                let property = own.or(taken).or_else(|| properties.iter().find(|p| p.name == index))?;
                let missing = property.optional.then_some(well_known::UNDEFINED);
                Some(self.union(&[property.ty].into_iter().chain(missing).collect::<Vec<_>>()))
            }
            _ => None,
        }
    }

    /// The object type an intersection of object types is.
    fn whole(&mut self, ty: TypeId) -> TypeId {
        let parts: Vec<TypeId> = self.conjuncts(ty).into_iter().map(|part| self.expand(part)).collect();
        self.intersect(&parts)
    }

    fn known_keys(&mut self, object: TypeId) -> TypeId {
        let object = self.whole(object);
        match self.get(object).clone() {
            Type::Object { .. } => {}
            Type::Union(members) => {
                let keys: Vec<TypeId> = members.into_iter().map(|member| self.known_keys(member)).collect();
                return self.shared_keys(&keys);
            }
            Type::Unknown | Type::Null | Type::Undefined | Type::NonPrimitive => return well_known::NEVER,
            Type::Never => {
                return self.union_in_order(&[well_known::STRING, well_known::NUMBER, well_known::SYMBOL]);
            }
            _ => return well_known::ERROR,
        }
        let mut keys = Vec::new();
        for property in self.declared_properties(object) {
            match property.name.as_str() {
                STRING_INDEX_KEY => keys.extend([well_known::STRING, well_known::NUMBER]),
                name if is_signature_key(name) => keys.extend(Self::index_type(name)),
                _ => keys.push(self.key_of(&property)),
            }
        }
        self.union_in_order(&keys)
    }

    /// The keys that are in every one of `keys`, those of the members of a union.
    pub(crate) fn shared_keys(&mut self, keys: &[TypeId]) -> TypeId {
        let Some((first, rest)) = keys.split_first().filter(|_| !keys.contains(&well_known::ERROR)) else {
            return well_known::ERROR;
        };
        let mut relations = Relations::default();
        let mut shared = self.members_in_order(*first);
        shared.retain(|key| rest.iter().all(|other| relations.would_fit(self, *key, *other)));
        self.union_in_order(&shared)
    }

    /// The utility type `name` of `args`, which are known, when their types alone say what it is.
    pub(crate) fn known_utility(&mut self, name: &str, args: &[TypeId]) -> Option<TypeId> {
        Some(match (name, args) {
            ("Partial" | "Required" | "Readonly", [object]) => self.modify(*object, name),
            ("Pick" | "Omit", [object, keys]) => {
                let keys = self.literal_names(*keys);
                let keep = name == "Pick";
                self.select(*object, |p| keys.contains(&p.name) == keep)
            }
            ("Record", [keys, value]) => self.record(*keys, *value),
            ("NonNullable", [well_known::UNKNOWN]) | ("ThisType", [_]) => self.object(Vec::new(), Vec::new()),
            ("NonNullable", [ty]) => {
                let is_nullish = |m: &TypeId| [well_known::NULL, well_known::UNDEFINED].contains(m);
                let kept: Vec<TypeId> = self.members_in_order(*ty).into_iter().filter(|m| !is_nullish(m)).collect();
                self.union_in_order(&kept)
            }
            (_, [ty]) => {
                let members = self.members_in_order(*ty).into_iter();
                let results = members.map(|member| self.known_of_member(name, member)).collect::<Option<Vec<_>>>()?;
                self.union_in_order(&results)
            }
            _ => return None,
        })
    }

    /// A utility type of one argument for one member of a union.
    fn known_of_member(&mut self, name: &str, ty: TypeId) -> Option<TypeId> {
        Some(match name {
            "Capitalize" | "Lowercase" | "Uncapitalize" | "Uppercase" => match self.get(ty).clone() {
                Type::StringLiteral(text) => self.intern(Type::StringLiteral(recased(name, &text))),
                Type::String | Type::Template { .. } => self.recased_template(name, ty),
                _ => ty,
            },
            "ReturnType" => self.last_call(ty).map_or(well_known::ERROR, |s| s.ret),
            "Parameters" => self.last_call(ty).map_or(well_known::ERROR, |s| self.parameters_tuple(&s)),
            "ThisParameterType" => self.last_call(ty).and_then(|s| s.this).unwrap_or(well_known::UNKNOWN),
            "OmitThisParameter" => match self.last_call(ty) {
                Some(signature) if signature.this.is_some() => {
                    self.object(Vec::new(), vec![Signature { this: None, ..signature }])
                }
                _ => ty,
            },
            "NoInfer" => ty,
            _ => return None,
        })
    }

    pub(crate) fn parameters_tuple(&mut self, signature: &Signature) -> TypeId {
        let signature = self.spread_params(signature);
        self.tuple_of_params(&signature.params)
    }

    /// The call signature a conditional type infers from: the last one of an overloaded function.
    pub(crate) fn last_call(&mut self, function: TypeId) -> Option<Signature> {
        let function = self.expand(function);
        match self.get(function) {
            Type::Object { calls, .. } => calls.last().cloned(),
            _ => None,
        }
    }

    /// `Partial`, `Required` or `Readonly` of an object type; a primitive stays as it is, as a mapped type over a
    /// primitive gives the primitive.
    fn modify(&mut self, object: TypeId, how: &str) -> TypeId {
        let Type::Object { properties, calls } = self.get(object).clone() else {
            return match self.get(object) {
                Type::String
                | Type::Template { .. }
                | Type::Number
                | Type::Native(_)
                | Type::Boolean
                | Type::BigInt
                | Type::Symbol
                | Type::StringLiteral(_)
                | Type::NumberLiteral(_)
                | Type::BigIntLiteral(_)
                | Type::BooleanLiteral(_)
                | Type::Undefined
                | Type::Null => object,
                _ if how == "Readonly" => self.readonly_of(object),
                _ => self.list_with_optional(object, how == "Partial").unwrap_or(well_known::ERROR),
            };
        };
        let properties = properties
            .into_iter()
            .map(|p| match how {
                "Partial" => Property { optional: true, ..p },
                "Required" => Property { optional: false, ..p },
                _ => Property { readonly: true, ..p },
            })
            .collect();
        self.object_like(object, Type::Object { properties, calls })
    }

    fn readonly_of(&mut self, ty: TypeId) -> TypeId {
        match self.get(ty).clone() {
            Type::Array { element, .. } => self.intern(Type::Array { element, readonly: true }),
            Type::Tuple { elements, shape, .. } => self.intern(Type::Tuple { elements, readonly: true, shape }),
            _ => well_known::ERROR,
        }
    }

    /// The properties of an object type that `keep` keeps.
    fn select(&mut self, object: TypeId, keep: impl Fn(&Property) -> bool) -> TypeId {
        if !matches!(self.get(object), Type::Object { .. }) {
            return well_known::ERROR;
        }
        let properties = self.declared_properties(object).into_iter().filter(|p| keep(p)).collect();
        self.object(properties, Vec::new())
    }

    /// `Record` of keys that are not literals: an index signature for `string` and one for `number`.
    fn record(&mut self, keys: TypeId, value: TypeId) -> TypeId {
        let named = self.members_in_order(keys).into_iter();
        let mut properties: Vec<Property> = named.filter_map(|key| self.property_at(key, value)).collect();
        for key in self.members(keys) {
            properties.extend(self.index_key(key).map(|name| Property::new(name, value)));
        }
        self.object(properties, Vec::new())
    }

    /// The names a union of string or number literal types, or of members of an enum, holds, in the order the program
    /// first writes them.
    pub(crate) fn literal_names(&self, keys: TypeId) -> Vec<String> {
        self.members_in_order(keys).into_iter().filter_map(|m| self.literal_name(m)).collect()
    }

    /// The property a literal type names; a member of an enum names what its value does.
    pub(crate) fn literal_name(&self, key: TypeId) -> Option<String> {
        match self.get(key) {
            Type::StringLiteral(s) => Some(s.clone()),
            Type::NumberLiteral(bits) => Some(crate::number_text(f64::from_bits(*bits))),
            Type::EnumMember { value, .. } => self.literal_name(*value),
            _ => None,
        }
    }
}

/// `text` as the utility type `name` writes it.
pub(crate) fn recased(name: &str, text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next();
    match (name, first) {
        ("Uppercase", _) => text.to_uppercase(),
        ("Lowercase", _) => text.to_lowercase(),
        ("Capitalize", Some(first)) => first.to_uppercase().chain(letters).collect(),
        ("Uncapitalize", Some(first)) => first.to_lowercase().chain(letters).collect(),
        _ => String::new(),
    }
}
