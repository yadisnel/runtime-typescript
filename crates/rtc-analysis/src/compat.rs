//! Which classes and object literals a type admits. Object types are structural, so a value of a type may be of any
//! class or literal that has the type's properties; the passes that ask what a receiver can be (reachability,
//! devirtualization, field access) all ask here. The answer is by the names of the properties and the class of the
//! private ones: it may admit too much and never too little.

use std::collections::BTreeSet;

use rtc_types::intern::{Access, Interner, Property, Type, TypeId};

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
    let mut objects = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending = vec![ty];
    while let Some(current) = pending.pop() {
        if !seen.insert(current) {
            continue;
        }
        if seen.len() > MAX_STEPS {
            return Admits::Anything;
        }
        match types.get(current) {
            Type::Union(members) => pending.extend(members),
            Type::Object { properties, .. } => objects.push(properties.clone()),
            Type::Instance { generic, .. } => pending.push(types.generic_body(*generic)),
            Type::Param(param) => match types.constraint(*param) {
                Some(constraint) => pending.push(constraint),
                None => return Admits::Anything,
            },
            Type::Error | Type::Unknown | Type::Utility { .. } => return Admits::Anything,
            _ => {}
        }
    }
    Admits::Objects(objects)
}

impl Admits {
    /// Whether an object with `properties` may be of the type.
    #[must_use]
    pub fn object(&self, properties: &[Property]) -> bool {
        match self {
            Admits::Anything => true,
            Admits::Objects(objects) => objects.iter().any(|wanted| has_all(properties, wanted)),
        }
    }
}

/// Whether an object with the properties `has` has the required ones of `wanted`; a private or protected one is the
/// same only when the same class declares it.
fn has_all(has: &[Property], wanted: &[Property]) -> bool {
    wanted.iter().filter(|w| !w.optional).all(|w| {
        let found = has.iter().find(|p| p.name == w.name);
        found.is_some_and(|p| w.access == Access::Public || p.access == w.access)
    })
}
