//! The order of the types in a union. It comes from what a type is: its kind, in the order of the
//! official compiler, then its value or its text, then its parts one after another. A class, an enum, a generic type and
//! a type parameter go by the module and the place that declare them. The number of a type is no part of it, because it
//! says which one was found first.

use std::cmp::Ordering;

use crate::intern::{Access, Interner, Property, Signature, Type, TypeId, ordered_bits};
use crate::layers::LayeredMap;

/// How many types inside types are compared; two that are the same down to there have the same place.
const MAX_DEPTH: usize = 16;

/// Something that the program declares and that a type names by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Declared {
    Param(u32),
    Generic(u32),
    Class(u32),
    Enum(u32),
}

/// What tells a declaration from the others.
#[derive(Clone, Debug)]
pub(crate) enum Origin {
    /// The module that declares it, where, and its name.
    Written(String, u32, String),
    /// Its name and what it is made of, when no module declares it.
    Made(String, Option<Declared>, Vec<TypeId>),
}

/// What the order knows besides the types.
#[derive(Clone, Debug, Default)]
pub(crate) struct Orders {
    origins: LayeredMap<Declared, Origin>,
    /// The objects that were given a name later, as they were made: a union has the same order before and after.
    unnamed: LayeredMap<TypeId, Type>,
}

impl Orders {
    /// Shares what is known so far with the copies made from now on.
    pub(crate) fn freeze(&mut self) {
        self.origins.freeze();
        self.unnamed.freeze();
    }

    /// Records that `declared` is the `name` that `module` declares at `at`.
    pub(crate) fn declare(&mut self, declared: Declared, (module, name): (&str, &str), at: u32) {
        self.origins.insert(declared, Origin::Written(module.to_owned(), at, name.to_owned()));
    }

    /// Records that `declared`, which no module declares, is called `name` and is made of `parts` and of `source`.
    pub(crate) fn derive(&mut self, declared: Declared, name: &str, (source, parts): (Option<Declared>, &[TypeId])) {
        self.origins.insert(declared, Origin::Made(name.to_owned(), source, parts.to_vec()));
    }

    /// What tells `declared` from the others.
    pub(crate) fn origin(&self, declared: Declared) -> Option<&Origin> {
        self.origins.get(&declared)
    }

    /// Keeps `object`, what `id` was before it was given a name.
    pub(crate) fn keep(&mut self, id: TypeId, object: &Type) {
        self.unnamed.insert_first(id, object.clone());
    }
}

impl Interner {
    /// The type `id` as it was made, before a declaration gave it a name.
    pub(crate) fn made(&self, id: TypeId) -> &Type {
        self.places.unnamed.get(&id).unwrap_or_else(|| self.get(id))
    }

    /// Which of two types goes first in a union.
    pub(crate) fn place_order(&self, a: TypeId, b: TypeId) -> Ordering {
        Comparison { types: self, depth: 0 }.types(a, b).then(a.cmp(&b))
    }
}

/// The place of the kind of a type among those of the others.
pub(crate) fn rank(ty: &Type) -> u8 {
    match ty {
        Type::Error => 0,
        Type::Unknown => 1,
        Type::Undefined => 2,
        Type::Null => 3,
        Type::Void => 4,
        Type::String => 5,
        Type::Number => 6,
        Type::Native(_) => 7,
        Type::BigInt => 8,
        Type::Boolean => 9,
        Type::Symbol => 10,
        Type::StringLiteral(_) => 11,
        Type::NumberLiteral(_) => 12,
        Type::BigIntLiteral(_) => 13,
        Type::BooleanLiteral(_) => 14,
        Type::EnumMember { .. } => 15,
        Type::NonPrimitive => 16,
        Type::Never => 17,
        Type::Param(_) => 18,
        Type::Class(_) => 19,
        Type::Instance { .. } => 20,
        Type::Array { .. } => 21,
        Type::Tuple { .. } => 22,
        Type::Object { .. } => 23,
        Type::Utility { .. } => 24,
        Type::Template { .. } => 25,
        Type::Union(_) => 26,
        Type::Intersection(_) => 27,
    }
}

/// The comparison of two types at `depth` types inside others.
#[derive(Clone, Copy)]
struct Comparison<'t> {
    types: &'t Interner,
    depth: usize,
}

impl Comparison<'_> {
    fn types(self, a: TypeId, b: TypeId) -> Ordering {
        if a == b || self.depth == MAX_DEPTH {
            return Ordering::Equal;
        }
        let inside = Self { depth: self.depth + 1, ..self };
        let (a, b) = (self.types.made(a), self.types.made(b));
        rank(a).cmp(&rank(b)).then_with(|| inside.same_kind(a, b))
    }

    fn lists(self, a: &[TypeId], b: &[TypeId]) -> Ordering {
        a.len().cmp(&b.len()).then_with(|| in_turn(a, b, |a, b| self.types(*a, *b)))
    }

    /// Two types of one kind.
    fn same_kind(self, a: &Type, b: &Type) -> Ordering {
        match (a, b) {
            (Type::Native(a), Type::Native(b)) => a.name().cmp(b.name()),
            (Type::BooleanLiteral(a), Type::BooleanLiteral(b)) => a.cmp(b),
            (Type::NumberLiteral(a), Type::NumberLiteral(b)) => ordered_bits(*a).cmp(&ordered_bits(*b)),
            (Type::BigIntLiteral(a), Type::BigIntLiteral(b)) | (Type::StringLiteral(a), Type::StringLiteral(b)) => {
                a.cmp(b)
            }
            (Type::Template { texts: a, parts }, Type::Template { texts: b, parts: others }) => {
                a.cmp(b).then_with(|| self.lists(parts, others))
            }
            (Type::Array { element: a, readonly }, Type::Array { element: b, readonly: other }) => {
                readonly.cmp(other).then_with(|| self.types(*a, *b))
            }
            (Type::Tuple { .. }, Type::Tuple { .. }) => self.tuples(a, b),
            (Type::Union(a), Type::Union(b)) | (Type::Intersection(a), Type::Intersection(b)) => self.lists(a, b),
            (
                Type::EnumMember { enum_id: a, name, value },
                Type::EnumMember { enum_id: b, name: other, value: other_value },
            ) => {
                let enums = self.declared(Declared::Enum(*a), Declared::Enum(*b));
                enums.then_with(|| self.types(*value, *other_value)).then_with(|| name.cmp(other))
            }
            (Type::Param(a), Type::Param(b)) => self.declared(Declared::Param(*a), Declared::Param(*b)),
            (Type::Class(a), Type::Class(b)) => self.declared(Declared::Class(*a), Declared::Class(*b)),
            (Type::Instance { generic: a, args }, Type::Instance { generic: b, args: others }) => {
                self.declared(Declared::Generic(*a), Declared::Generic(*b)).then_with(|| self.lists(args, others))
            }
            (Type::Utility { name: a, args }, Type::Utility { name: b, args: others }) => {
                a.cmp(b).then_with(|| self.lists(args, others))
            }
            (Type::Object { properties: a, calls }, Type::Object { properties: b, calls: others }) => {
                let properties = in_turn(a, b, |a, b| self.properties(a, b));
                let sizes = (a.len(), calls.len()).cmp(&(b.len(), others.len()));
                properties.then(sizes).then_with(|| in_turn(calls, others, |a, b| self.signatures(a, b)))
            }
            // The rest have no parts.
            _ => Ordering::Equal,
        }
    }

    fn tuples(self, a: &Type, b: &Type) -> Ordering {
        let (
            Type::Tuple { elements: a, readonly, shape },
            Type::Tuple { elements: b, readonly: other_readonly, shape: other },
        ) = (a, b)
        else {
            return Ordering::Equal;
        };
        let endings = match (shape.ending, other.ending) {
            (Some(a), Some(b)) => a.count.cmp(&b.count).then_with(|| self.types(a.types, b.types)),
            (a, b) => a.is_some().cmp(&b.is_some()),
        };
        let shapes = (readonly, shape.optional, shape.rest).cmp(&(other_readonly, other.optional, other.rest));
        self.lists(a, b).then(shapes).then(endings)
    }

    fn declared(self, a: Declared, b: Declared) -> Ordering {
        if a == b || self.depth == MAX_DEPTH {
            return Ordering::Equal;
        }
        let inside = Self { depth: self.depth + 1, ..self };
        let origins = &self.types.places.origins;
        match (origins.get(&a), origins.get(&b)) {
            (Some(Origin::Written(a, at, name)), Some(Origin::Written(b, place, other))) => {
                (a, at, name).cmp(&(b, place, other))
            }
            (Some(Origin::Made(a, source, parts)), Some(Origin::Made(b, from, others))) => {
                let sources = match (source, from) {
                    (Some(a), Some(b)) => inside.declared(*a, *b),
                    (a, b) => a.is_some().cmp(&b.is_some()),
                };
                a.cmp(b).then(sources).then_with(|| inside.lists(parts, others))
            }
            (Some(Origin::Written(..)), _) => Ordering::Less,
            (_, Some(Origin::Written(..))) => Ordering::Greater,
            _ => a.cmp(&b),
        }
    }

    fn access(self, a: Access, b: Access) -> Ordering {
        let place = |access| match access {
            Access::Public => (0, None),
            Access::Protected(class) => (1, Some(class)),
            Access::Private(class) => (2, Some(class)),
        };
        let ((a, class), (b, other)) = (place(a), place(b));
        a.cmp(&b).then_with(|| match (class, other) {
            (Some(a), Some(b)) => self.declared(Declared::Class(a), Declared::Class(b)),
            _ => Ordering::Equal,
        })
    }

    fn properties(self, a: &Property, b: &Property) -> Ordering {
        let flags = |p: &Property| (p.optional, p.readonly, p.place as u8, p.setter.is_some());
        let setters = || match (a.setter, b.setter) {
            (Some(a), Some(b)) => self.types(a.ty, b.ty).then_with(|| self.access(a.access, b.access)),
            _ => Ordering::Equal,
        };
        let types = a.name.cmp(&b.name).then_with(|| self.types(a.ty, b.ty));
        let keys = || match (a.key, b.key) {
            (Some(a), Some(b)) => self.types(a, b),
            (a, b) => a.is_some().cmp(&b.is_some()),
        };
        let marks = types.then_with(|| flags(a).cmp(&flags(b))).then_with(|| self.access(a.access, b.access));
        marks.then_with(setters).then_with(keys)
    }

    fn signatures(self, a: &Signature, b: &Signature) -> Ordering {
        let params = in_turn(&a.params, &b.params, |a, b| {
            let types = self.types(a.ty, b.ty);
            types.then_with(|| (&a.name, a.optional, a.rest).cmp(&(&b.name, b.optional, b.rest)))
        });
        let generic =
            || in_turn(&a.type_params, &b.type_params, |a, b| self.declared(Declared::Param(*a), Declared::Param(*b)));
        let sizes = |s: &Signature| (s.params.len(), s.type_params.len(), s.method, s.predicate.is_some());
        let told =
            |s: &Signature| s.predicate.as_ref().and_then(|p| p.ty).into_iter().chain(s.this).collect::<Vec<_>>();
        let sizes = sizes(a).cmp(&sizes(b)).then(params);
        sizes.then_with(|| self.types(a.ret, b.ret)).then_with(generic).then_with(|| self.lists(&told(a), &told(b)))
    }
}

/// The first difference between two lists, as far as the shorter one goes.
fn in_turn<T>(a: &[T], b: &[T], compare: impl Fn(&T, &T) -> Ordering) -> Ordering {
    let pairs = a.iter().zip(b).map(|(a, b)| compare(a, b));
    pairs.into_iter().find(|order| order.is_ne()).unwrap_or(Ordering::Equal)
}
