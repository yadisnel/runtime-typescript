//! Which classes and object literals a type admits. Object types are structural, so a value of a type may be of any
//! class or literal that has the type's properties; the passes that ask what a receiver can be (reachability,
//! devirtualization, field access) all ask here. The answer is by the names of the properties, what kinds of value they
//! hold and the class of the private ones: it may admit too much and never too little.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use rtc_types::fast_hash::Map;
use rtc_types::intern::{
    Access, Interner, NUMBER_INDEX_KEY, Parameter, Property, STRING_INDEX_KEY, Signature, Type, TypeId, well_known,
};

use crate::inherited::is_inherited;
use crate::mono::THEN;
use crate::natives;

/// The method that gives the iterator of an object, the only property of an `Iterable`.
const ITERATOR: &str = "[Symbol.iterator]";

/// The end of the names of the members of `std/` that no program can name.
const HIDDEN: char = '$';

/// What values a type admits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admits {
    /// Any object: the type says nothing of it.
    Anything,
    /// The objects that have the required properties of one of these object types.
    Objects(Vec<Wanted>),
}

/// The properties of an object type, as an object is asked for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// The index signatures.
    indexed: Vec<Property>,
    /// The others. Those that only the objects of a class have come first, since they tell the most.
    named: Vec<Property>,
}

impl Wanted {
    fn new(properties: impl IntoIterator<Item = Property>) -> Self {
        let is_index = |p: &Property| [NUMBER_INDEX_KEY, STRING_INDEX_KEY].contains(&p.name.as_str());
        let (indexed, mut named): (Vec<_>, Vec<_>) = properties.into_iter().partition(is_index);
        named.sort_by_key(|p| p.access == Access::Public);
        Self { indexed, named }
    }
}

/// How deep type parameters and generic types are followed to their object types.
const MAX_STEPS: usize = 64;

/// What `ty` admits.
#[must_use]
pub fn admits(types: &Interner, ty: TypeId) -> Admits {
    let Some(parts) = parts(types, ty) else { return Admits::Anything };
    let objects = parts.into_iter().filter_map(|part| match types.get(part) {
        Type::Object { properties, .. } if types.is_last_step(part) => {
            Some(Wanted::new(properties.iter().map(may_be_none)))
        }
        Type::Object { properties, .. } => {
            // The checker asked for the members of the interface, and not for those of the class with its place.
            let asked = types.asked_by_interface(part);
            Some(Wanted::new(asked.unwrap_or_else(|| properties.clone())))
        }
        Type::NonPrimitive => Some(Wanted::new([])),
        _ => None,
    });
    Admits::Objects(objects.collect())
}

/// Whether every value of `ty` is a function, `undefined` or `null`: no instance of a class can be called.
#[must_use]
pub fn is_function(types: &Interner, ty: TypeId) -> bool {
    parts(types, ty).is_some_and(|parts| {
        parts.into_iter().all(|part| match types.get(part) {
            Type::Object { properties, calls } => properties.is_empty() && !calls.is_empty(),
            Type::Undefined | Type::Null => true,
            _ => false,
        })
    })
}

/// The type of the first parameter of a function of type `ty`, when it has one signature and that is no rest one.
#[must_use]
pub fn first_taken(types: &Interner, ty: TypeId) -> Option<TypeId> {
    let mut found = None;
    for part in parts(types, ty)? {
        match types.get(part) {
            Type::Object { calls, .. } if found.is_none() => {
                let [call] = calls.as_slice() else { return None };
                found = Some(call.params.first().filter(|first| !first.rest && !first.optional)?.ty);
            }
            Type::Undefined | Type::Null => {}
            _ => return None,
        }
    }
    found
}

/// The property `property` of the last step of an iterator: a generator that never returns has one when it is closed.
fn may_be_none(property: &Property) -> Property {
    let ty = if property.ty == well_known::NEVER { well_known::UNDEFINED } else { property.ty };
    Property { ty, ..property.clone() }
}

/// The members of a promise: an object type that asks for another one admits none.
const OF_PROMISES: [&str; 4] = [THEN, "catch", "finally", "[Symbol.toStringTag]"];

/// Whether a value of type `ty` may be a promise. What a function without a result gives may be one that its type
/// hides.
#[must_use]
pub fn may_be_promise(types: &Interner, ty: TypeId) -> bool {
    let Some(parts) = parts(types, ty) else { return true };
    let is_of_promises = |p: &Property| p.access == Access::Public && OF_PROMISES.contains(&p.name.as_str());
    parts.into_iter().any(|part| match types.get(part) {
        Type::Object { properties, calls } => {
            calls.is_empty() && properties.iter().filter(|p| !p.optional).all(is_of_promises)
        }
        Type::NonPrimitive | Type::Void => true,
        _ => false,
    })
}

/// The types of what the method `name` of a value of type `ty` gives; none when the type does not say it. A list, a
/// text or a number has no method of the program.
#[must_use]
pub fn given_by(types: &Interner, ty: TypeId, name: &str) -> Option<Vec<TypeId>> {
    let mut out = Vec::new();
    for part in parts(types, ty)? {
        match types.get(part) {
            Type::Object { properties, .. } => {
                let method = properties.iter().find(|p| p.name == name && p.access == Access::Public)?;
                for part in parts(types, method.ty)? {
                    match types.get(part) {
                        Type::Object { calls, .. } if !calls.is_empty() => out.extend(calls.iter().map(|c| c.ret)),
                        Type::Undefined => {}
                        _ => return None,
                    }
                }
            }
            Type::NonPrimitive => return None,
            _ => {}
        }
    }
    Some(out)
}

/// Whether every call of a function of type `ty` gives a promise.
#[must_use]
pub fn gives_promise(types: &Interner, ty: TypeId) -> bool {
    let has_then = |p: &Property| p.name == THEN && !p.optional;
    let is_promise =
        |part: TypeId| matches!(types.get(part), Type::Object { properties, .. } if properties.iter().any(has_then));
    let is_all = |ty: TypeId, holds: &dyn Fn(TypeId) -> bool| {
        parts(types, ty).is_some_and(|parts| !parts.is_empty() && parts.into_iter().all(holds))
    };
    is_all(ty, &|part| match types.get(part) {
        Type::Object { calls, .. } => !calls.is_empty() && calls.iter().all(|call| is_all(call.ret, &is_promise)),
        _ => false,
    })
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

/// Whether no literal is a value of type `ty`: it has a member that only the instances of a class have, or it is an
/// interface with the place of a class of `std/` and a method that no literal writes, which `is_written` tells.
#[must_use]
pub fn has_no_literal(types: &Interner, ty: TypeId, is_written: impl Fn(&str) -> bool) -> bool {
    let is_missing = |p: &Property| !p.optional && is_function(types, p.ty) && !is_written(&p.name);
    parts(types, ty).is_some_and(|parts| {
        parts.into_iter().all(|part| match types.get(part) {
            Type::Object { properties, .. } => match types.asked_by_interface(part) {
                Some(asked) => asked.iter().any(|p| p.access != Access::Public || is_missing(p)),
                None => properties.iter().any(|p| p.access != Access::Public),
            },
            Type::Undefined | Type::Null => true,
            _ => false,
        })
    })
}

/// Whether an array or a tuple may be a value of the object type `ty`: `is_member` says that every list has a property.
#[must_use]
pub fn may_be_list(types: &Interner, ty: TypeId, is_member: impl Fn(&str) -> bool) -> bool {
    let is_index = |name: &str| name == NUMBER_INDEX_KEY || name.parse::<u32>().is_ok();
    let Some(parts) = parts(types, ty) else { return true };
    parts.into_iter().any(|part| match types.get(part) {
        Type::Object { properties, .. } => {
            properties.iter().filter(|p| !p.optional).all(|p| is_index(&p.name) || is_member(&p.name))
        }
        Type::NonPrimitive => true,
        _ => false,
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

/// The types that `ty` is a union of, with the instantiations followed; none when a value of it may have members that
/// they do not say, as one of a type parameter or of an intersection.
fn alternatives(types: &Interner, ty: TypeId) -> Option<Vec<TypeId>> {
    let (mut out, mut pending) = (Vec::new(), vec![ty]);
    for _ in 0..MAX_STEPS {
        let Some(current) = pending.pop() else { return Some(out) };
        match types.get(current) {
            Type::Union(members) => pending.extend(members),
            Type::Instance { generic, .. } => pending.push(types.generic_body(*generic)),
            Type::Param(_) | Type::Intersection(_) | Type::Error | Type::Unknown | Type::Utility { .. } => return None,
            _ => out.push(current),
        }
    }
    None
}

/// Whether what a method takes or gives as the type `one` is not what another does as `other`, as their object types say
/// it: none of them goes where the other is asked for. A field is not asked this, since the object that it holds may
/// have more properties than its type says.
fn is_apart(types: &Interner, one: TypeId, other: TypeId) -> bool {
    let (Some(ones), Some(others)) = (alternatives(types, one), alternatives(types, other)) else { return false };
    let properties = |ty: TypeId| match types.get(ty) {
        Type::Object { properties, calls } if calls.is_empty() => Some(properties.as_slice()),
        _ => None,
    };
    let is_pair_apart = |a: TypeId, b: TypeId| {
        kind(types, a) & kind(types, b) == 0
            || properties(a).zip(properties(b)).is_some_and(|(a, b)| are_apart(types, a, b))
    };
    ones.iter().all(|a| others.iter().all(|b| is_pair_apart(*a, *b)))
}

/// The same for two objects with the properties `one` and `other`.
fn are_apart(types: &Interner, one: &[Property], other: &[Property]) -> bool {
    let is_index = |p: &Property| [NUMBER_INDEX_KEY, STRING_INDEX_KEY].contains(&p.name.as_str());
    if one.iter().chain(other).any(is_index) {
        return false;
    }
    let find = |all: &[Property], name: &str| all.iter().position(|p| p.name == name);
    // The classes of `std/` have members that their interfaces do not say.
    let is_asked = |p: &&Property| p.access == Access::Public && !p.optional && !p.name.ends_with(HIDDEN);
    let lacks = |has: &[Property], wanted: &[Property]| {
        wanted.iter().filter(is_asked).any(|p| find(has, &p.name).is_none() && !is_inherited(&p.name))
    };
    let is_other_kind = |a: &Property| {
        let b = find(other, &a.name).map(|at| &other[at]).filter(is_asked);
        b.is_some_and(|b| match (alternatives(types, a.ty), alternatives(types, b.ty)) {
            (Some(ones), Some(others)) => {
                let kinds = |all: Vec<TypeId>| all.into_iter().fold(0, |kinds, ty| kinds | kind(types, ty));
                kinds(ones) & kinds(others) == 0
            }
            _ => false,
        })
    };
    (lacks(one, other) && lacks(other, one)) || one.iter().filter(is_asked).any(is_other_kind)
}

impl Admits {
    /// Whether an object whose properties only the running program knows may be of the type: it gets there from an
    /// `unknown` that the program narrowed, so that every property the type asks for is `unknown`, or it is the one
    /// with the groups of a match, whose type has an index signature.
    #[must_use]
    pub fn dynamic(&self) -> bool {
        let is_named = |p: &Property| p.name != STRING_INDEX_KEY && !p.optional;
        let is_known = |p: &Property| is_named(p) && (p.ty != well_known::UNKNOWN || p.access != Access::Public);
        match self {
            Admits::Anything => true,
            Admits::Objects(objects) => {
                objects.iter().any(|wanted| !wanted.indexed.iter().chain(&wanted.named).any(is_known))
            }
        }
    }

    /// Whether an object with `properties` may be of the type.
    #[must_use]
    pub fn object(&self, types: &Interner, properties: &[Property]) -> bool {
        self.object_by(properties, &|has, wanted| may_fit(types, has, wanted))
    }

    /// The same, with what `fits` knows of `types`.
    #[must_use]
    pub fn known_object(&self, types: &Interner, properties: &[Property], fits: &Fits) -> bool {
        self.object_by(properties, &|has, wanted| fits.may_fit(types, has, wanted))
    }

    fn object_by(&self, properties: &[Property], may_fit: &impl Fn(&Property, &Property) -> bool) -> bool {
        match self {
            Admits::Anything => true,
            Admits::Objects(objects) => objects.iter().any(|wanted| has_all(properties, wanted, may_fit)),
        }
    }
}

/// How many parts the pairs of [`Fits`] are in, so that the threads seldom wait for each other.
const PARTS: usize = 16;

/// Whether a value of each type compared so far may be one of another, for the types of one interner: many objects have
/// properties of the same types.
#[derive(Debug, Default)]
pub struct Fits([Mutex<Map<(TypeId, TypeId), bool>>; PARTS]);

impl Fits {
    fn may_fit(&self, types: &Interner, has: &Property, wanted: &Property) -> bool {
        if has.optional && wanted.optional {
            return true;
        }
        let pair = (has.ty, wanted.ty);
        let part = &self.0[(pair.0.index() ^ pair.1.index()) as usize % PARTS];
        let known = part.lock().unwrap_or_else(PoisonError::into_inner).get(&pair).copied();
        known.unwrap_or_else(|| {
            let fits = may_fit(types, has, wanted);
            part.lock().unwrap_or_else(PoisonError::into_inner).insert(pair, fits);
            fits
        })
    }
}

/// Whether an object with the properties `has` has the required ones of `wanted`, with a value of a kind each takes. An
/// index signature asks for no property: it says what each one is, or each one with a number for a name.
fn has_all(
    has: &[Property],
    Wanted { indexed, named }: &Wanted,
    may_fit: &impl Fn(&Property, &Property) -> bool,
) -> bool {
    let held = |w: &Property| has.iter().find(|p| p.name == w.name);
    let is_there = |w: &Property| match held(w) {
        Some(p) => may_be_same(p.access, w.access),
        // Every object inherits the common members, as a class that does not declare `toLocaleString`.
        None => w.optional || is_inherited(&w.name),
    };
    let is_indexed = |p: &Property, w: &Property| w.name == STRING_INDEX_KEY || p.name.parse::<f64>().is_ok();
    // Most objects lack some name, and what a property holds takes longer to compare.
    named.iter().all(is_there)
        && indexed.iter().all(|w| has.iter().all(|p| !is_indexed(p, w) || may_fit(p, w)))
        && named.iter().all(|w| held(w).is_none_or(|p| may_fit(p, w)))
}

/// Whether a member of access `has` may be the one of access `wanted`. A private one is the same only when the same
/// class declares it; a subclass declares a protected one again, with its access or as a public one.
fn may_be_same(has: Access, wanted: Access) -> bool {
    match wanted {
        Access::Public => true,
        Access::Protected(_) => !matches!(has, Access::Private(_)),
        Access::Private(_) => has == wanted,
    }
}

/// A set of kinds of values, a bit each.
pub(crate) type Kinds = u16;

const EVERY_KIND: Kinds = Kinds::MAX;
const NOTHING: Kinds = 1;
const NUMBER: Kinds = 1 << 1;
const STRING: Kinds = 1 << 2;
const BOOLEAN: Kinds = 1 << 3;
const BIGINT: Kinds = 1 << 4;
const SYMBOL: Kinds = 1 << 5;
const FUNCTION: Kinds = 1 << 6;
const LIST: Kinds = 1 << 7;
const OBJECT: Kinds = 1 << 8;
/// `null`, where it is told from `undefined`.
const NULL: Kinds = 1 << 9;

/// How deep the results of functions and the elements of arrays are compared.
const DEPTH: usize = 3;

/// How two types are compared.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Whether a value of the first may be used as one of the second.
    Given,
    /// Whether one value may be of both, as the parameters of a method are compared: either of them may have more
    /// values, and so may the types inside.
    Shared,
}

/// Whether a value of the type of `has` may be one of the type of `wanted`.
fn may_fit(types: &Interner, has: &Property, wanted: &Property) -> bool {
    if has.optional && wanted.optional {
        return true;
    }
    let (Some(given), Some(taken)) = (parts(types, has.ty), parts(types, wanted.ty)) else { return true };
    let fits = |a, b| parts_overlap(types, (a, b), Way::Given, DEPTH) && number_fits(types, a, b);
    given.iter().any(|a| taken.iter().any(|b| fits(*a, *b)))
}

/// Whether a number of type `given` may be where one of type `taken` is asked for; any other value may. A `number` may
/// be a literal in the range of a native type.
fn number_fits(types: &Interner, given: TypeId, taken: TypeId) -> bool {
    match (types.get(given), types.get(taken)) {
        (Type::Native(given), Type::Native(taken)) => given.widens_to(*taken),
        (Type::Native(given), Type::Number) => given.widens_to_number(),
        _ => true,
    }
}

/// Whether a number of type `one` and one of type `other` may be the same argument. No literal tells the type of a
/// parameter, so a `number` and an `i64` are not: neither holds all the values of the other.
fn may_be_one_number(types: &Interner, one: TypeId, other: TypeId) -> bool {
    match (types.get(one), types.get(other)) {
        (Type::Native(one), Type::Native(other)) => one.widens_to(*other) || other.widens_to(*one),
        (Type::Native(native), Type::Number) | (Type::Number, Type::Native(native)) => native.widens_to_number(),
        _ => true,
    }
}

fn is_taken(types: &Interner, (given, taken): (TypeId, TypeId), way: Way, depth: usize) -> bool {
    parts_overlap(types, (given, taken), way, depth) && may_be_one_number(types, given, taken)
}

/// Whether some kind of value that `given` has may be the argument of a parameter of type `taken`.
fn takes_some(types: &Interner, given: TypeId, taken: TypeId, depth: usize) -> bool {
    let (Some(givens), Some(takens)) = (parts(types, given), parts(types, taken)) else { return true };
    overlap(types, (given, taken), Way::Shared, depth)
        && givens.iter().any(|a| takens.iter().any(|b| is_taken(types, (*a, *b), Way::Shared, depth)))
        && !is_apart(types, given, taken)
}

fn overlap(types: &Interner, (one, other): (TypeId, TypeId), way: Way, depth: usize) -> bool {
    if depth > 0
        && let (Some(one), Some(other)) = (types.promised(one), types.promised(other))
    {
        // A promise without a value goes where one of any value is asked for, and the other way round.
        let is_empty = |ty| types.members(ty).iter().any(|ty| kind(types, *ty) == NOTHING || is_never(types, *ty));
        return is_empty(one) || is_empty(other) || overlap(types, (one, other), way, depth - 1);
    }
    let (Some(ones), Some(others)) = (parts(types, one), parts(types, other)) else { return true };
    ones.iter().any(|a| others.iter().any(|b| parts_overlap(types, (*a, *b), way, depth)))
        && !is_apart(types, one, other)
}

fn parts_overlap(types: &Interner, (one, other): (TypeId, TypeId), way: Way, depth: usize) -> bool {
    if kind(types, one) & kind(types, other) == 0 {
        return false;
    }
    match (types.get(one), types.get(other)) {
        _ if depth == 0 => true,
        (Type::Array { element: a, .. }, Type::Array { element: b, .. }) => overlap(types, (*a, *b), way, depth - 1),
        (Type::Tuple { elements: a, shape: one, .. }, Type::Tuple { elements: b, shape: other, .. })
            if one.is_fixed() && other.is_fixed() =>
        {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| overlap(types, (*a, *b), way, depth - 1))
        }
        (Type::Object { calls: a, .. }, Type::Object { calls: b, .. }) if !a.is_empty() && !b.is_empty() => {
            // A function whose result nobody reads may give anything.
            a.iter().any(|a| b.iter().any(|b| calls_overlap(types, (a, b), way, depth - 1)))
        }
        _ => true,
    }
}

/// Whether each kind of value that `given` has may be one of the type `taken`.
fn takes(types: &Interner, given: TypeId, taken: TypeId, depth: usize) -> bool {
    let (Some(given), Some(taken)) = (parts(types, given), parts(types, taken)) else { return true };
    given.iter().all(|a| taken.iter().any(|b| is_taken(types, (*a, *b), Way::Given, depth)))
}

/// Whether a function with the signature `has` may be used as one with `wanted`: it asks for no more arguments, and
/// each of its parameters takes what a call gives. The parameters of a method relate in either direction, so one of
/// them only has to take some of it. One that gives a value is never one that does not return. One function may be of
/// two types whichever of them has more parameters.
fn calls_overlap(types: &Interner, (has, wanted): (&Signature, &Signature), way: Way, depth: usize) -> bool {
    let asked = has.params.iter().filter(|p| !p.optional && !p.rest).count();
    let is_given = way == Way::Given;
    if is_given && asked > wanted.params.len() && !wanted.params.iter().any(|p| p.rest) {
        return false;
    }
    let gives_nothing = |ret| parts(types, ret).is_none_or(|parts| parts.iter().any(|p| is_never(types, *p)));
    if is_given && is_never(types, wanted.ret) && !gives_nothing(has.ret) {
        return false;
    }
    // A function whose result nobody reads may give anything.
    let is_unread = |call: &Signature| matches!(types.get(call.ret), Type::Void);
    let mut params = has.params.iter().zip(&wanted.params).take_while(|(a, b)| !a.rest && !b.rest);
    // An optional parameter also takes `undefined`, which its type may not say.
    let is_strict = is_given && !has.method && !wanted.method;
    let fits = |a: &Parameter, b: &Parameter| {
        if is_strict && !a.optional { takes(types, b.ty, a.ty, depth) } else { takes_some(types, b.ty, a.ty, depth) }
    };
    params.all(|(a, b)| (a.optional && b.optional) || fits(a, b))
        && (is_unread(has) || is_unread(wanted) || overlap(types, (has.ret, wanted.ret), way, depth))
}

fn is_never(types: &Interner, ty: TypeId) -> bool {
    matches!(types.get(ty), Type::Never)
}

/// What a member of a value of no declared type holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Number,
    Text,
    Function,
}

const NUMBER_MEMBERS: &[&str] = &["toExponential", "toFixed", "toPrecision"];

const FUNCTION_MEMBERS: &[&str] = &["apply", "bind", "call"];

const LIST_MEMBERS: &[&str] = &[
    "at",
    "concat",
    "copyWithin",
    "entries",
    "every",
    "fill",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "pop",
    "push",
    "reduce",
    "reduceRight",
    "reverse",
    "shift",
    "slice",
    "some",
    "sort",
    "splice",
    "toReversed",
    "toSorted",
    "toSpliced",
    "unshift",
    "values",
    "with",
];

const STRING_MEMBERS: &[&str] = &[
    "at",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "concat",
    "endsWith",
    "includes",
    "indexOf",
    "isWellFormed",
    "lastIndexOf",
    "localeCompare",
    "match",
    "matchAll",
    "normalize",
    "padEnd",
    "padStart",
    "repeat",
    "replace",
    "replaceAll",
    "search",
    "slice",
    "split",
    "startsWith",
    "substr",
    "substring",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toUpperCase",
    "toWellFormed",
    "trim",
    "trimEnd",
    "trimStart",
];

/// What the member `name` of the values of `kind`, holds; none when they do not have it.
fn held_by(kind: Kinds, name: &str) -> Option<Held> {
    let methods = match kind {
        NUMBER => NUMBER_MEMBERS,
        STRING => STRING_MEMBERS,
        FUNCTION => FUNCTION_MEMBERS,
        LIST => LIST_MEMBERS,
        _ => &[],
    };
    match name {
        "length" if matches!(kind, STRING | FUNCTION | LIST) => Some(Held::Number),
        "name" if kind == FUNCTION => Some(Held::Text),
        "description" if kind == SYMBOL => Some(Held::Text),
        name => (is_inherited(name) || methods.contains(&name)).then_some(Held::Function),
    }
}

/// The kinds of values, other than those of a declared type, that have the required ones of `properties`.
fn kinds_with(types: &Interner, properties: &[Property]) -> Kinds {
    // An element, the iterator, and a name of the compiler's own.
    let is_named = |p: &Property| p.name.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$');
    let holds = |kind: Kinds, p: &Property| held_by(kind, &p.name).is_some_and(|held| may_hold(types, p.ty, held));
    let has = |kind: Kinds, p: &Property| !is_named(p) || holds(kind, p);
    let kinds = [NUMBER, STRING, BOOLEAN, BIGINT, SYMBOL, FUNCTION, LIST];
    let having = kinds.into_iter().filter(|kind| properties.iter().filter(|p| !p.optional).all(|p| has(*kind, p)));
    having.fold(0, |all, kind| all | kind)
}

/// Whether a property of type `ty` may be the member of a value that is no object, which holds `held`.
fn may_hold(types: &Interner, ty: TypeId, held: Held) -> bool {
    let Some(parts) = parts(types, ty) else { return true };
    parts.into_iter().any(|part| match types.get(part) {
        Type::Number | Type::Native(_) => held == Held::Number,
        Type::String => held == Held::Text,
        Type::Object { calls, .. } => calls.is_empty() || held == Held::Function,
        _ => false,
    })
}

/// The kinds of values that a field of type `ty` holds, with `null` apart from `undefined`.
pub(crate) fn kinds_in(types: &Interner, ty: TypeId) -> Kinds {
    let one = |part: TypeId| if *types.get(part) == Type::Null { NULL } else { kind(types, part) };
    parts(types, ty).map_or(EVERY_KIND, |parts| parts.into_iter().fold(0, |all, part| all | one(part)))
}

/// Whether some kind of value is of both types.
#[must_use]
pub fn share_some_kind(types: &Interner, one: TypeId, other: TypeId) -> bool {
    kinds_in(types, one) & kinds_in(types, other) != 0
}

/// Whether the only values that may be of both types are objects that are no function and no list.
#[must_use]
pub fn share_only_objects(types: &Interner, one: TypeId, other: TypeId) -> bool {
    kinds_in(types, one) & kinds_in(types, other) == OBJECT
}

fn kind(types: &Interner, part: TypeId) -> Kinds {
    match types.get(part) {
        Type::Undefined | Type::Null | Type::Void => NOTHING,
        Type::Number | Type::NumberLiteral(_) | Type::Native(_) => NUMBER,
        Type::String | Type::Template { .. } | Type::StringLiteral(_) => STRING,
        Type::Boolean | Type::BooleanLiteral(_) => BOOLEAN,
        Type::BigInt | Type::BigIntLiteral(_) => BIGINT,
        Type::Symbol => SYMBOL,
        Type::EnumMember { value, .. } => kind(types, *value),
        Type::Object { calls, .. } if !calls.is_empty() => FUNCTION,
        // An object type of members that a string, an array or a function has takes them too.
        Type::Object { properties, .. } => OBJECT | kinds_with(types, properties),
        Type::NonPrimitive => OBJECT | FUNCTION | LIST,
        Type::Array { .. } | Type::Tuple { .. } => LIST,
        _ => EVERY_KIND,
    }
}

/// Whether what a value of type `ty` holds is read by the type it was made with: a list, a promise or an `Iterable`
/// holds its values as its own type says, so the objects of one shape have it with one type.
pub(crate) fn is_read_as_made(types: &mut Interner, ty: TypeId) -> bool {
    let ty = types.expand(ty);
    types.members(ty).into_iter().any(|member| {
        if types.promised(member).is_some() {
            return true;
        }
        let member = types.expand(member);
        match types.get(member).clone() {
            Type::Array { .. } | Type::Tuple { .. } => true,
            Type::Object { properties, calls } => {
                calls.is_empty() && matches!(properties.as_slice(), [only] if only.name == ITERATOR)
            }
            Type::Intersection(parts) => parts.into_iter().any(|part| is_read_as_made(types, part)),
            _ => false,
        }
    })
}
