//! Which classes and object literals a type admits. Object types are structural, so a value of a type may be of any
//! class or literal that has the type's properties; the passes that ask what a receiver can be (reachability,
//! devirtualization, field access) all ask here. The answer is by the names of the properties, what kinds of value they
//! hold and the class of the private ones: it may admit too much and never too little.

use std::collections::BTreeSet;

use rtc_types::intern::{Access, Interner, Parameter, Property, Signature, Type, TypeId};

use crate::natives;

/// What values a type admits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admits {
    /// Any object: the type says nothing of it.
    Anything,
    /// The objects that have the required properties of one of these object types.
    Objects(Vec<Vec<Property>>),
}

/// How deep type parameters and generic types are followed to their object types.
const MAX_STEPS: usize = 64;

/// What `ty` admits.
#[must_use]
pub fn admits(types: &Interner, ty: TypeId) -> Admits {
    let Some(parts) = parts(types, ty) else { return Admits::Anything };
    let objects = parts.into_iter().filter_map(|part| match types.get(part) {
        Type::Object { properties, .. } => Some(properties.clone()),
        Type::NonPrimitive => Some(Vec::new()),
        _ => None,
    });
    Admits::Objects(objects.collect())
}

/// Whether a value of type `ty` may be one of the library or of the language core: an array, a string, a number, or
/// an object whose class the program does not declare. An object type without a member the library never has admits
/// them, since types are structural.
#[must_use]
pub fn may_be_library(types: &Interner, ty: TypeId) -> bool {
    let Some(parts) = parts(types, ty) else { return true };
    parts.into_iter().any(|part| match types.get(part) {
        Type::Object { properties, .. } => {
            properties.iter().filter(|p| !p.optional).all(|p| natives::is_library_member(&p.name))
        }
        Type::Undefined | Type::Null | Type::Void | Type::Never | Type::Class(_) => false,
        _ => true,
    })
}

/// The types `ty` is made of, with unions, instantiations and constraints followed; none when it may be anything.
fn parts(types: &Interner, ty: TypeId) -> Option<Vec<TypeId>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending = vec![ty];
    while let Some(current) = pending.pop() {
        if !seen.insert(current) {
            continue;
        }
        if seen.len() > MAX_STEPS {
            return None;
        }
        match types.get(current) {
            Type::Union(members) | Type::Intersection(members) => pending.extend(members),
            Type::Instance { generic, .. } => pending.push(types.generic_body(*generic)),
            Type::Param(param) => pending.push(types.constraint(*param)?),
            Type::Error | Type::Unknown | Type::Utility { .. } => return None,
            _ => out.push(current),
        }
    }
    Some(out)
}

impl Admits {
    /// Whether an object with `properties` may be of the type.
    #[must_use]
    pub fn object(&self, types: &Interner, properties: &[Property]) -> bool {
        match self {
            Admits::Anything => true,
            Admits::Objects(objects) => objects.iter().any(|wanted| has_all(types, properties, wanted)),
        }
    }
}

/// Whether an object with the properties `has` has the required ones of `wanted`, with a value of a kind each takes.
fn has_all(types: &Interner, has: &[Property], wanted: &[Property]) -> bool {
    wanted.iter().all(|w| match has.iter().find(|p| p.name == w.name) {
        Some(p) => may_be_same(p.access, w.access) && may_fit(types, p, w),
        None => w.optional,
    })
}

/// Whether a member of access `has` may be the one of access `wanted`. A private one is the same only when the same class
/// declares it; a subclass declares a protected one again, with its access or as a public one.
fn may_be_same(has: Access, wanted: Access) -> bool {
    match wanted {
        Access::Public => true,
        Access::Protected(_) => !matches!(has, Access::Private(_)),
        Access::Private(_) => has == wanted,
    }
}

/// A set of kinds of values, a bit each.
type Kinds = u16;

const EVERY_KIND: Kinds = Kinds::MAX;
const NOTHING: Kinds = 1;
const NUMBER: Kinds = 1 << 1;
const STRING: Kinds = 1 << 2;
const BOOLEAN: Kinds = 1 << 3;
const BIGINT: Kinds = 1 << 4;
const SYMBOL: Kinds = 1 << 5;
const FUNCTION: Kinds = 1 << 6;
const OBJECT: Kinds = 1 << 7;

/// How deep the results of functions and the elements of arrays are compared.
const DEPTH: usize = 3;

/// Whether a value of the type of `has` may be one of the type of `wanted`.
fn may_fit(types: &Interner, has: &Property, wanted: &Property) -> bool {
    (has.optional && wanted.optional) || overlap(types, has.ty, wanted.ty, DEPTH)
}

fn overlap(types: &Interner, one: TypeId, other: TypeId, depth: usize) -> bool {
    let (Some(ones), Some(others)) = (parts(types, one), parts(types, other)) else { return true };
    ones.iter().any(|a| others.iter().any(|b| parts_overlap(types, (*a, *b), depth)))
}

fn parts_overlap(types: &Interner, (one, other): (TypeId, TypeId), depth: usize) -> bool {
    if kind(types, one) & kind(types, other) == 0 {
        return false;
    }
    match (types.get(one), types.get(other)) {
        _ if depth == 0 => true,
        (Type::Array { element: a, .. }, Type::Array { element: b, .. }) => overlap(types, *a, *b, depth - 1),
        (Type::Object { calls: a, .. }, Type::Object { calls: b, .. }) if !a.is_empty() && !b.is_empty() => {
            // A function whose result nobody reads may give anything.
            a.iter().any(|a| b.iter().any(|b| calls_overlap(types, (a, b), depth - 1)))
        }
        _ => true,
    }
}

/// Whether each kind of value that `given` has may be one of the type `taken`.
fn takes(types: &Interner, given: TypeId, taken: TypeId, depth: usize) -> bool {
    let (Some(given), Some(taken)) = (parts(types, given), parts(types, taken)) else { return true };
    given.iter().all(|a| taken.iter().any(|b| parts_overlap(types, (*a, *b), depth)))
}

/// Whether a function with the signature `has` may be used as one with `wanted`: it asks for no more arguments, and
/// each of its parameters takes what a call gives. The parameters of a method relate in either direction, so one of
/// them only has to take some of it.
fn calls_overlap(types: &Interner, (has, wanted): (&Signature, &Signature), depth: usize) -> bool {
    let asked = has.params.iter().filter(|p| !p.optional && !p.rest).count();
    if asked > wanted.params.len() && !wanted.params.iter().any(|p| p.rest) {
        return false;
    }
    // A function whose result nobody reads may give anything.
    let is_unread = |call: &Signature| matches!(types.get(call.ret), Type::Void);
    let mut params = has.params.iter().zip(&wanted.params).take_while(|(a, b)| !a.rest && !b.rest);
    // An optional parameter also takes `undefined`, which its type may not say.
    let is_strict = !has.method && !wanted.method;
    let fits = |a: &Parameter, b: &Parameter| {
        if is_strict && !a.optional { takes(types, b.ty, a.ty, depth) } else { overlap(types, b.ty, a.ty, depth) }
    };
    params.all(|(a, b)| (a.optional && b.optional) || fits(a, b))
        && (is_unread(has) || is_unread(wanted) || overlap(types, has.ret, wanted.ret, depth))
}

fn kind(types: &Interner, part: TypeId) -> Kinds {
    match types.get(part) {
        Type::Undefined | Type::Null | Type::Void => NOTHING,
        Type::Number | Type::NumberLiteral(_) => NUMBER,
        Type::String | Type::StringLiteral(_) => STRING,
        Type::Boolean | Type::BooleanLiteral(_) => BOOLEAN,
        Type::BigInt => BIGINT,
        Type::Symbol => SYMBOL,
        Type::EnumMember { value, .. } => kind(types, *value),
        Type::Object { calls, .. } if !calls.is_empty() => FUNCTION,
        // Of the values of the library, only a promise has this member.
        Type::Object { properties, .. } if properties.iter().any(|p| p.name == "then" && !p.optional) => OBJECT,
        Type::Object { .. } if !may_be_library(types, part) => OBJECT,
        Type::NonPrimitive => OBJECT | FUNCTION,
        // An object type of members that a string or a function has takes them too.
        Type::Array { .. } | Type::Tuple { .. } => OBJECT,
        _ => EVERY_KIND,
    }
}
