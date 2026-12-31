//! What is known of a utility type of the library that waits for a type parameter: the bounds of a
//! conditional one, and what a mapped one gives for each key, as those of the types a program writes the same way.

use crate::binder::Checker;
use crate::indexed_types::{Bounds, INDEXED};
use crate::intern::{Type, TypeId, well_known};
use crate::mapped_relations::Template;
use crate::type_ops::KEYOF;

impl Checker {
    /// Records what the utility type `ty`, `name` of `args`, gives for each of its keys when it is a mapped type, and
    /// gives what is known of it.
    pub(crate) fn utility_bounds(&mut self, ty: TypeId, name: &str, args: &[TypeId]) -> Bounds {
        if let Some(template) = self.utility_template(name, args) {
            self.types.set_template(ty, template);
        }
        Bounds { read: self.utility_read(name, args), write: well_known::NEVER }
    }

    /// `{ [P in Keys]: Object[P] }` or `{ [P in Keys]: Value }`, for the utility types that are mapped types.
    fn utility_template(&mut self, name: &str, args: &[TypeId]) -> Option<Template> {
        let (source, keys) = match (name, args) {
            ("Partial" | "Required" | "Readonly", [object]) => (Some(*object), self.keyof(*object)),
            ("Pick", [object, keys]) => (Some(*object), *keys),
            ("Omit", [object, left_out]) => {
                let keys = self.keyof(*object);
                (Some(*object), self.utility("Exclude", &[keys, *left_out]))
            }
            ("Record", [keys, _]) => (None, *keys),
            _ => return None,
        };
        let key = self.key_parameter(keys);
        let named = self.types.intern(Type::Param(key));
        let own = source.map(|object| self.indexed_type(object, named));
        Some(Template {
            source,
            position: None,
            keys,
            key,
            name: None,
            value: own.unwrap_or_else(|| args[args.len() - 1]),
            own,
            optional: name == "Partial",
            required: name == "Required",
        })
    }

    /// What a value of the utility type `name` of `args` is at least.
    fn utility_read(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        match (name, args) {
            // `T extends U ? T : never` gives values of both, and the others the type itself.
            ("Extract", [ty, other]) => self.types.intersect(&[*ty, *other]),
            ("NoInfer", [ty]) => *ty,
            ("Exclude" | "Awaited", [ty, ..]) => self.narrowed_argument(name, *ty, args),
            ("Capitalize" | "Lowercase" | "Uncapitalize" | "Uppercase", _) => {
                let known = self.utility_of_known(name, args);
                if known == well_known::ERROR { well_known::STRING } else { known }
            }
            ("Record", [keys, value]) => {
                let keys = self.least_keys(*keys);
                let keys = self.types.members_in_order(keys).into_iter();
                let properties = keys.filter_map(|key| self.types.property_at(key, *value)).collect();
                self.types.object(properties, Vec::new())
            }
            ("Pick", [object, keys]) => self.known_pick(*object, *keys),
            ("Omit", [object, left_out]) => {
                let keys = self.keyof(*object);
                let keys = self.utility("Exclude", &[keys, *left_out]);
                self.known_pick(*object, keys)
            }
            _ => self.utility_of_known(name, args),
        }
    }

    /// What `Exclude` and `Awaited` give of `ty`, the first of `args`: a value of it, and of what they give of its
    /// constraint.
    fn narrowed_argument(&mut self, name: &str, ty: TypeId, args: &[TypeId]) -> TypeId {
        let known = self.constraint_of(ty);
        if self.is_bare(known) {
            return ty;
        }
        let kept = self.utility_of_known(name, args);
        if [known, well_known::ERROR].contains(&kept) { ty } else { self.types.intersect(&[ty, kept]) }
    }

    /// The properties known of `Pick<object, keys>`.
    fn known_pick(&mut self, object: TypeId, keys: TypeId) -> TypeId {
        let least = self.least_keys(keys);
        let known: Vec<TypeId> = self.types.members(least).into_iter().filter(|key| !self.types.waits(*key)).collect();
        let known = self.types.union(&known);
        let whole = self.constraint_of(object);
        if !matches!(self.types.get(whole), Type::Union(_)) {
            return self.utility_of_known("Pick", &[object, known]);
        }
        // A union has the properties every member has.
        let mut properties = Vec::new();
        for key in self.types.members_in_order(known) {
            let Some(name) = self.types.literal_name(key) else { continue };
            if let Some(ty) = self.property(whole, &name) {
                properties.extend(self.types.property_at(key, ty));
            }
        }
        self.types.object(properties, Vec::new())
    }

    /// The keys there are at least among `keys`, which wait for a type parameter: those of the constraint of `T` for
    /// `keyof T`, and what a conditional type keeps of them. A type parameter over keys may be none of them, and stays.
    pub(crate) fn least_keys(&mut self, keys: TypeId) -> TypeId {
        match self.types.get(keys).clone() {
            Type::Utility { name, args } if name == KEYOF => self.known_keys_of(args[0]),
            Type::Utility { name, args } if name != INDEXED && !args.is_empty() => {
                let least = self.least_keys(args[0]);
                if self.types.waits(least) {
                    return keys;
                }
                let args: Vec<TypeId> = std::iter::once(least).chain(args[1..].iter().copied()).collect();
                self.utility(&name, &args)
            }
            Type::Union(members) => {
                let least: Vec<TypeId> = members.into_iter().map(|member| self.least_keys(member)).collect();
                self.types.union(&least)
            }
            Type::Intersection(members) => {
                let least: Vec<TypeId> = members.into_iter().map(|member| self.least_keys(member)).collect();
                self.types.intersect(&least)
            }
            _ => keys,
        }
    }

    /// The keys known of `object`: those of its constraint.
    fn known_keys_of(&mut self, object: TypeId) -> TypeId {
        let known = self.constraint_of(object);
        if self.is_bare(known) {
            return well_known::NEVER;
        }
        // A union has the keys every member has.
        let each: Vec<TypeId> = self.types.members(known).into_iter().map(|member| self.keys_of(member)).collect();
        if each.contains(&well_known::ERROR) { well_known::ERROR } else { self.types.intersect(&each) }
    }

    /// The utility type `name` of what is known of `args`.
    fn utility_of_known(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        let mut known: Vec<TypeId> = args.iter().map(|arg| self.constraint_of(*arg)).collect();
        // Nothing is known of the properties of a type that may be any.
        if known.first().is_some_and(|object| self.is_bare(*object)) {
            known[0] = self.types.object(Vec::new(), Vec::new());
        }
        if known.iter().any(|arg| *arg == well_known::ERROR || self.types.waits(*arg)) {
            return well_known::ERROR;
        }
        self.utility(name, &known)
    }
}

impl Template {
    /// The type whose properties the mapped type takes as they are, and what that has for each key: `T` and `T[P]` for
    /// `{ [P in K]: T[P] }`.
    pub(crate) fn copied(&self, types: &crate::intern::Interner) -> Option<(TypeId, TypeId)> {
        if let (Some(object), Some(own)) = (self.source, self.own) {
            return Some((object, own));
        }
        match types.get(self.value) {
            Type::Utility { name, args } if name == INDEXED && *types.get(args[1]) == Type::Param(self.key) => {
                Some((args[0], self.value))
            }
            _ => None,
        }
    }
}
