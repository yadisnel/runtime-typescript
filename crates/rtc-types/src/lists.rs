//! Which object types take a value that is no object of the program (009 FR-001, 019 FR-017): an array or a tuple, or a
//! primitive. `{ length: number }` takes a string and any list, and an interface with some method that arrays have takes
//! one when its results may be those of an array.

use crate::intern::{Interner, NUMBER_INDEX_KEY, Property, Signature, Type, TypeId, well_known};
use crate::relate::{Relations, apparent_member};

/// The primitives with members that a value of an object type may be.
const PRIMITIVES: [TypeId; 5] =
    [well_known::STRING, well_known::NUMBER, well_known::BOOLEAN, well_known::BIGINT, well_known::SYMBOL];

/// Whether the values of the primitive type `primitive` have the member `name`.
pub fn has_member(types: &mut Interner, primitive: TypeId, name: &str) -> bool {
    apparent_member(types, primitive, name).is_some()
}

/// What is known of the types asked about so far.
#[derive(Debug, Default)]
pub struct Lists {
    relations: Relations,
}

impl Lists {
    /// Whether an array or a tuple may be a value of type `ty` that is seen as an object.
    pub fn admitted(&mut self, types: &mut Interner, ty: TypeId) -> bool {
        let ty = types.expand(ty);
        match types.get(ty).clone() {
            Type::Union(members) => members.iter().any(|member| self.admitted(types, *member)),
            Type::Intersection(members) => members.iter().all(|member| self.admitted(types, *member)),
            Type::Param(param) => types.constraint(param).is_none_or(|constraint| self.admitted(types, constraint)),
            Type::Object { properties, calls } => calls.is_empty() && self.fits(types, properties),
            Type::NonPrimitive | Type::Error | Type::Unknown | Type::Utility { .. } => true,
            _ => false,
        }
    }

    /// The types of the primitives that the object type `ty` takes, for `{ length: number }` a string: they have its
    /// members, and one at least of those it may lack.
    pub fn primitives(&mut self, types: &mut Interner, ty: TypeId) -> Vec<TypeId> {
        let ty = types.expand(ty);
        let Type::Object { properties, calls } = types.get(ty).clone() else { return Vec::new() };
        if !calls.is_empty() {
            return Vec::new();
        }
        let mut found = PRIMITIVES.to_vec();
        found.retain(|primitive| {
            let has_some = properties.iter().any(|own| has_member(types, *primitive, &own.name));
            has_some && self.relations.assignable(types, *primitive, ty)
        });
        found
    }

    /// Whether a list has `properties`. The answer for every array is between those for `any[]`, whose elements fit any
    /// type, and `never[]`, whose members give no element: `at` gives `undefined`, which is no `number`.
    fn fits(&mut self, types: &mut Interner, properties: Vec<Property>) -> bool {
        let kept = properties.into_iter().filter(|property| !is_of_tuples(types, property)).collect::<Vec<_>>();
        let kept = kept.into_iter().map(|property| loose(types, property)).collect();
        let wanted = types.object(kept, Vec::new());
        [well_known::ERROR, well_known::NEVER].into_iter().all(|element| {
            let list = types.intern(Type::Array { element, readonly: false });
            self.relations.assignable(types, list, wanted)
        })
    }
}

/// Whether `property` is one that a tuple has and an array lacks: an element, or a length of its own.
fn is_of_tuples(types: &Interner, property: &Property) -> bool {
    let is_element = property.name != NUMBER_INDEX_KEY && property.name.parse::<u32>().is_ok();
    is_element || (property.name == "length" && matches!(types.get(property.ty), Type::NumberLiteral(_)))
}

/// `property` with its functions seen as methods, whose parameters relate in either direction: those of a `never[]` take
/// nothing, and those of another array do.
fn loose(types: &mut Interner, property: Property) -> Property {
    let Type::Object { properties, calls } = types.get(property.ty).clone() else { return property };
    if calls.is_empty() {
        return property;
    }
    let calls = calls.into_iter().map(|call| Signature { method: true, ..call }).collect();
    Property { ty: types.object(properties, calls), ..property }
}
