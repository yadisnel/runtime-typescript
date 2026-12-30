//! Indexed access types that wait for a type parameter (007 FR-001): `T[K]` is a type of its own until an instantiation
//! gives its parts. It is read as what its constraints give, and takes what every property it may name takes.

use rtc_swc::ast::TsType;
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::intern::{Access, Interner, Type, TypeId, well_known};
use crate::relate::Relations;
use crate::type_ops::KEYOF;

/// The name a deferred `T[K]` is kept under, which no program can spell as a type name.
pub(crate) const INDEXED: &str = "[]";

/// How many type parameters a constraint leads through.
const MAX_CONSTRAINTS: usize = 8;

/// What is known of a `T[K]` or a `keyof T` before its parameters have types.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    /// What a value of the type is at least.
    pub read: TypeId,
    /// What a value must be for any property it may name to take it.
    pub write: TypeId,
}

impl Checker {
    /// `object[index]`, worked out when neither names a type parameter.
    pub(crate) fn indexed_type(&mut self, object: TypeId, index: TypeId) -> TypeId {
        let args = [object, index];
        if args.contains(&well_known::ERROR) {
            return well_known::ERROR;
        }
        let object = self.types.expand(object);
        // Each key of `Record<K, V>` gives `V`, whatever `K` is.
        if let Type::Utility { name, args } = self.types.get(object).clone()
            && name == "Record"
            && self.assignable(index, args[0])
        {
            return args[1];
        }
        if let Some(ty) = self.mapped_at(object, index) {
            return if self.gives_each_apart(object, index) { self.waiting_index(object, index, ty) } else { ty };
        }
        if let Type::Intersection(parts) = self.types.get(object).clone()
            && self.types.waits(object)
        {
            return self.indexed_parts(&parts, index);
        }
        if !self.types.waits(object) && !self.types.waits(index) {
            let found = self.properties_at(object, index);
            return if found.is_empty() { well_known::ERROR } else { self.types.union_in_order(&found) };
        }
        let ty = self.types.intern(Type::Utility { name: INDEXED.to_owned(), args: args.to_vec() });
        if self.types.bounds(ty).is_none() {
            // A constraint may name the type itself.
            self.types.set_bounds(ty, Bounds { read: well_known::ERROR, write: well_known::ERROR });
            let bounds = self.bounds_of(object, index);
            self.types.set_bounds(ty, bounds);
        }
        ty
    }

    /// Whether `object`, a mapped type that waits, may give for `index` a union with a member for each key, which its
    /// template with all the keys at once is not: `{ [K in keyof T]: { key: K } }[keyof T]`.
    fn gives_each_apart(&self, object: TypeId, index: TypeId) -> bool {
        let Some(template) = self.types.template(object) else { return false };
        let is_property = matches!(self.types.get(template.value), Type::Utility { name, args }
            if name == INDEXED && !self.types.mentions_any(args[0], &[template.key]));
        let is_key = *self.types.get(template.value) == Type::Param(template.key);
        self.types.waits(index) && !is_property && !is_key && self.types.mentions_any(template.value, &[template.key])
    }

    /// `object[index]` as a type that waits, known to be `known`.
    fn waiting_index(&mut self, object: TypeId, index: TypeId, known: TypeId) -> TypeId {
        let ty = self.types.intern(Type::Utility { name: INDEXED.to_owned(), args: vec![object, index] });
        // With keys that `as` names, `known` is this type already.
        if ty != known {
            self.types.set_bounds(ty, Bounds { read: known, write: known });
        }
        ty
    }

    /// `(A & B)[index]`, one of which waits for a type parameter: `A[index] & B[index]`. Of a part that may lack such a
    /// key nothing is known, and no value is one of it for sure.
    fn indexed_parts(&mut self, parts: &[TypeId], index: TypeId) -> TypeId {
        let mut each = Vec::new();
        for part in parts {
            let keys = self.keyof(*part);
            if keys != well_known::ERROR && self.assignable(index, keys) {
                each.push(self.indexed_type(*part, index));
            } else if self.types.waits(*part) || self.types.waits(index) {
                let ty = self.types.intern(Type::Utility { name: INDEXED.to_owned(), args: vec![*part, index] });
                if self.types.bounds(ty).is_none() {
                    self.types.set_bounds(ty, Bounds { read: well_known::UNKNOWN, write: well_known::NEVER });
                }
                each.push(ty);
            }
        }
        if each.is_empty() { well_known::ERROR } else { self.types.intersect(&each) }
    }

    /// The name of `index` that is a private or protected member of what `object`, a type that waits, is at least.
    fn hidden_member(&mut self, object: TypeId, index: TypeId) -> Option<String> {
        let names = self.literal_keys(index);
        if names.is_empty() {
            return None;
        }
        let known = self.constraint_of(object);
        let is_hidden = |checker: &Self, member: TypeId, name: &str| match checker.types.get(member) {
            Type::Object { properties, .. } => {
                properties.iter().any(|property| property.name == name && property.access != Access::Public)
            }
            _ => false,
        };
        let members = self.types.members(known);
        let members: Vec<TypeId> = members.into_iter().map(|member| self.opened(member)).collect();
        names.into_iter().find(|name| members.iter().any(|member| is_hidden(self, *member, name)))
    }

    /// TS2536 for an index that may be no key of its object, when one of the two waits for a type parameter, and TS4105
    /// for one that names a member that is not public.
    pub(crate) fn check_index_type(&mut self, object: TypeId, index: TypeId, at: Span) {
        if [object, index].contains(&well_known::ERROR) || !(self.types.waits(object) || self.types.waits(index)) {
            return;
        }
        if self.types.waits(object)
            && let Some(name) = self.hidden_member(object, index)
        {
            let message = format!("Private or protected member '{name}' cannot be accessed on a type parameter.");
            self.report_official(4105, at, message);
            return;
        }
        let keys = self.keys_written(object);
        if keys == well_known::ERROR || self.assignable(index, keys) {
            return;
        }
        let (index, object) = (self.types.display(index), self.types.display(object));
        self.report_official(2536, at, format!("Type '{index}' cannot be used to index type '{object}'."));
    }

    /// `keyof object`, also of a mapped type that waits and of which only what is written is known yet, as while the
    /// declarations are read.
    fn keys_written(&mut self, object: TypeId) -> TypeId {
        let expanded = self.types.expand(object);
        let Type::Utility { name, args } = self.types.get(expanded).clone() else { return self.keyof(object) };
        if self.types.template(expanded).is_some() || !crate::waiting_places::waits_at_place(&name) {
            return self.keyof(object);
        }
        let template = self.at_place(&name, &args, |checker, written| match written {
            TsType::TsMappedType(mapped) => checker.mapped_template(mapped, &name),
            _ => None,
        });
        match template.flatten() {
            Some(template) => self.keys_given(&template),
            None => self.keyof(object),
        }
    }

    /// `object[index]` of a value: the error type when nothing can be told of it yet.
    pub(crate) fn known_indexed(&mut self, object: TypeId, index: TypeId) -> TypeId {
        let ty = self.indexed_type(object, index);
        let waits = matches!(self.types.get(ty), Type::Utility { .. });
        if waits && self.read_as(ty) == well_known::ERROR { well_known::ERROR } else { ty }
    }

    /// `keyof object` while `object` waits for a type parameter: some keys, and at least those of its constraint.
    pub(crate) fn deferred_keys(&mut self, object: TypeId) -> TypeId {
        let ty = self.types.intern(Type::Utility { name: KEYOF.to_owned(), args: vec![object] });
        if self.types.bounds(ty).is_none() {
            let read = self.types.union(&[well_known::STRING, well_known::NUMBER, well_known::SYMBOL]);
            self.types.set_bounds(ty, Bounds { read, write: well_known::ERROR });
            let known = self.constraint_of(object);
            let write = if self.is_bare(known) { well_known::NEVER } else { self.keys_of(known) };
            self.types.set_bounds(ty, Bounds { read, write });
        }
        ty
    }

    /// Whether nothing is known of the properties of a type: that of a parameter without a constraint, or with one that
    /// has none.
    pub(crate) fn is_bare(&self, ty: TypeId) -> bool {
        match self.types.get(ty) {
            Type::Unknown | Type::NonPrimitive => true,
            Type::Object { properties, calls } => properties.is_empty() && calls.is_empty(),
            _ => false,
        }
    }

    /// The types `object[index]` may have, one for each key.
    fn properties_at(&mut self, object: TypeId, index: TypeId) -> Vec<TypeId> {
        let object = self.opened(object);
        if index == well_known::NUMBER && matches!(self.types.get(object), Type::Array { .. } | Type::Tuple { .. }) {
            return vec![self.element_of(object)];
        }
        let keys = self.literal_keys(index);
        if let Type::Tuple { elements, shape, .. } = self.types.get(object).clone() {
            let found = keys.iter().filter_map(|key| match key.parse() {
                // The type of an element of the rest does not say that it may not be there, as a read of it does.
                Ok(index) => shape.position(elements.len(), index).map(|position| elements[position]),
                Err(_) => self.property(object, key),
            });
            return found.collect();
        }
        if matches!(self.types.get(object), Type::Array { .. }) || self.types.get(object).is_text() {
            let at = |c: &mut Self, key: &String| {
                if key.parse::<f64>().is_ok() { Some(c.element_of(object)) } else { c.property(object, key) }
            };
            return keys.iter().filter_map(|key| at(self, key)).collect();
        }
        keys.iter().filter_map(|key| self.property(object, key)).collect()
    }

    /// Whether `index` may be any key of a type that is not known, which may have more than its constraint.
    fn is_open_key(&self, index: TypeId) -> bool {
        match self.types.get(index) {
            Type::Param(param) => self.types.constraint(*param).is_some_and(|bound| self.is_open_key(bound)),
            Type::Utility { name, args } => name == KEYOF && self.types.waits(args[0]),
            Type::Union(members) => members.iter().any(|member| self.is_open_key(*member)),
            Type::Intersection(members) => {
                let is_kind = |ty: &TypeId| matches!(*ty, well_known::STRING | well_known::NUMBER | well_known::SYMBOL);
                // `keyof T & string` leaves out the keys that are no strings, and `keyof T & "a"` all but one.
                let mut others = members.iter().filter(|member| !is_kind(member));
                others.all(|member| self.is_open_key(*member))
            }
            _ => false,
        }
    }

    fn bounds_of(&mut self, object: TypeId, index: TypeId) -> Bounds {
        const OPEN: Bounds = Bounds { read: well_known::ERROR, write: well_known::ERROR };
        // `Record<K, V>[K]` is `V`, whatever keys `K` gives.
        if let Some(value) = self.mapped_constraint(object).and_then(|mapped| self.mapped_at(mapped, index)) {
            return Bounds { read: value, write: value };
        }
        let object = self.constraint_of(object);
        if matches!(self.types.get(object), Type::Utility { .. }) {
            return OPEN;
        }
        if self.is_bare(object) {
            return Bounds { read: well_known::UNKNOWN, write: well_known::NEVER };
        }
        if self.is_open_key(index)
            && let Some(bounds) = self.bounds_of_list(object)
        {
            return bounds;
        }
        // What a mapped type gives for `K` is its template with `K`, which rt does not keep.
        if self.declared.mapped_objects.contains(&object) {
            return OPEN;
        }
        if object != well_known::ERROR && self.is_open_key(index) {
            let value = self.indexed_by_signature(object, well_known::STRING);
            return value.map_or(Bounds { read: well_known::UNKNOWN, write: well_known::NEVER }, |value| Bounds {
                read: value,
                write: value,
            });
        }
        let index = self.constraint_of(index);
        let found = self.properties_at(object, index);
        if found.is_empty() {
            return OPEN;
        }
        Bounds { read: self.types.union(&found), write: self.types.intersect(&found) }
    }

    /// The mapped type that waits which constrains the type parameter `ty`.
    fn mapped_constraint(&self, ty: TypeId) -> Option<TypeId> {
        let mut current = ty;
        for _ in 0..MAX_CONSTRAINTS {
            let Type::Param(param) = self.types.get(current) else { break };
            current = self.types.constraint(*param)?;
        }
        (current != ty && self.types.template(current).is_some()).then_some(current)
    }

    /// What is known of `list[K]` when `K` is any of its keys: an element, its length or one of its methods. Nothing
    /// fits all of them.
    fn bounds_of_list(&mut self, list: TypeId) -> Option<Bounds> {
        if !matches!(self.types.get(list), Type::Array { .. } | Type::Tuple { .. }) {
            return None;
        }
        let members = ["length", "at"].map(|name| self.property(list, name));
        let all: Vec<TypeId> = [Some(self.element_of(list))].into_iter().chain(members).flatten().collect();
        Some(Bounds { read: self.types.union(&all), write: well_known::NEVER })
    }

    /// What is known of a type: the constraint of a type parameter, `unknown` without one, and the keys of the
    /// constraint for `keyof T`.
    pub(crate) fn constraint_of(&mut self, ty: TypeId) -> TypeId {
        let mut current = ty;
        for _ in 0..MAX_CONSTRAINTS {
            current = match self.types.get(current).clone() {
                Type::Param(param) => self.types.constraint(param).unwrap_or(well_known::UNKNOWN),
                Type::Intersection(members) => {
                    let known: Vec<TypeId> = members.into_iter().map(|part| self.constraint_of(part)).collect();
                    return self.types.intersect(&known);
                }
                Type::Union(members) => {
                    let known: Vec<TypeId> = members.into_iter().map(|member| self.constraint_of(member)).collect();
                    return self.types.union(&known);
                }
                Type::Utility { name, args } if name == KEYOF => {
                    let object = self.constraint_of(args[0]);
                    let object = self.opened(object);
                    return self.keys_of(object);
                }
                Type::Utility { name, .. } if name == INDEXED || crate::waiting_places::waits_at_place(&name) => {
                    match self.types.bounds(current) {
                        Some(bounds) => bounds.read,
                        None => return well_known::ERROR,
                    }
                }
                Type::Utility { .. } if self.types.bounds(current).is_some() => self.read_as(current),
                _ => return self.opened(current),
            };
        }
        well_known::ERROR
    }

    /// The member `name` of a type that waits for a type parameter: that of what is known of it.
    pub(crate) fn waiting_member(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        let known = match self.types.bounds(object) {
            Some(bounds) => bounds.read,
            None => self.apparent_utility(object),
        };
        match known {
            // Nothing is known of the value, which has no member then.
            well_known::UNKNOWN => None,
            well_known::ERROR => Some(well_known::ERROR),
            _ if known == object => Some(well_known::ERROR),
            _ => self.property(known, name),
        }
    }

    /// The type an operator or a condition reads a value of type `ty` as: what is known of an indexed access.
    pub(crate) fn read_as(&self, ty: TypeId) -> TypeId {
        self.types.bounds(ty).map_or(ty, |bounds| bounds.read)
    }
}

impl Interner {
    /// The objects of `A[K]` and `B[K]`, two types that wait for the same index.
    pub(crate) fn objects_at_one_index(&self, one: TypeId, other: TypeId) -> Option<(TypeId, TypeId)> {
        match (self.waiting(one), self.waiting(other)) {
            ((INDEXED, &[object, index]), (INDEXED, &[into, at])) if index == at => Some((object, into)),
            _ => None,
        }
    }

    /// The name and the parts of a type that waits for a type parameter.
    fn waiting(&self, ty: TypeId) -> (&str, &[TypeId]) {
        match self.get(ty) {
            Type::Utility { name, args } => (name, args),
            _ => ("", &[]),
        }
    }
}

impl Relations {
    /// The relation of two types one of which waits for a type parameter.
    pub(crate) fn waiting_fits(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        if matches!(types.get(source), Type::Utility { .. }) {
            self.indexed_fits(types, source, target)
        } else {
            self.fits_indexed(types, source, target)
        }
    }

    /// Whether a value of `source`, which waits for a type parameter, fits `target`: as the same property of the same
    /// object or a key of it, or as what its constraints give.
    fn indexed_fits(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        // What is known of it goes first: a union may have thousands of members to compare one by one.
        if types.template(source).is_none()
            && let Some(bounds) = types.bounds(source)
            && self.assignable(types, bounds.read, target)
        {
            return true;
        }
        if let Type::Union(members) = types.get(target).clone()
            && members.iter().any(|member| self.assignable(types, source, *member))
        {
            return true;
        }
        let pairs = match (types.waiting(source), types.waiting(target)) {
            ((INDEXED, &[object, index]), (INDEXED, &[into, at])) => vec![(object, into), (index, at)],
            // An object with more properties has more keys.
            ((KEYOF, &[object]), (KEYOF, &[of])) => vec![(of, object)],
            // The same conditional or mapped type of types that fit.
            ((one, given), (other, wanted)) if one == other && ![INDEXED, KEYOF, ""].contains(&one) => {
                given.iter().copied().zip(wanted.iter().copied()).collect()
            }
            _ => Vec::new(),
        };
        if !pairs.is_empty() && pairs.into_iter().all(|(from, to)| self.assignable(types, from, to)) {
            return true;
        }
        // Two mapped types were compared key by key.
        if types.template(source).is_some() && types.template(target).is_some() {
            return false;
        }
        types.bounds(source).is_none_or(|bounds| self.assignable(types, bounds.read, target))
    }

    /// Whether `source` fits whatever `target`, which waits for a type parameter, turns out to be.
    fn fits_indexed(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        types.bounds(target).is_none_or(|bounds| self.assignable(types, source, bounds.write))
    }
}
