//! An object related to a union by the values of the properties that tell its members apart: `{ on: boolean }` fits
//! `{ on: true } | { on: false }`, and `{ v: string | undefined }` fits `{ v: string } | { v: undefined }`.

use crate::intern::{Interner, Property, Type, TypeId, well_known};
use crate::relate::Relations;

/// How many objects one object may stand for, one per combination of the values of its discriminants.
const COMBINATIONS: usize = 25;

impl Relations {
    /// Whether each object that `from`, the type `source`, stands for, one per combination of the members of its
    /// discriminants, fits a member of the union `target`.
    pub(crate) fn fits_by_discriminant(
        &mut self,
        types: &mut Interner,
        source: TypeId,
        from: &Type,
        target: TypeId,
    ) -> bool {
        let Type::Object { properties, calls } = from else { return false };
        let members: Vec<TypeId> = types.members(target).into_iter().map(|member| types.expand(member)).collect();
        let mut parts = vec![properties.clone()];
        for (place, property) in properties.iter().enumerate() {
            if !tells_apart(types, &members, &property.name) {
                continue;
            }
            let values = values(types, property);
            if parts.len() * values.len() > COMBINATIONS {
                return false;
            }
            let with = |part: &Vec<Property>, value: TypeId| {
                let mut part = part.clone();
                part[place] = Property { ty: value, optional: false, ..part[place].clone() };
                part
            };
            parts = parts.iter().flat_map(|part| values.iter().map(|value| with(part, *value))).collect();
        }
        parts.len() > 1
            && parts.into_iter().all(|properties| {
                let part = types.intern(Type::Object { properties, calls: calls.clone() });
                part != source && self.assignable(types, part, target)
            })
    }
}

/// Whether the objects `members` differ in the type of their property `name`, which is a value in one of them.
fn tells_apart(types: &Interner, members: &[TypeId], name: &str) -> bool {
    let own = |member: &TypeId| match types.get(*member) {
        Type::Object { properties, .. } => properties.iter().find(|p| p.name == name).map(|p| p.ty),
        _ => None,
    };
    let found: Vec<TypeId> = members.iter().filter_map(own).collect();
    found.iter().any(|ty| *ty != found[0]) && found.iter().any(|ty| types.is_unit_type(*ty))
}

/// The types a property may hold one at a time, `undefined` among them when it may be missing.
/// The official compiler leaves the missing one out and takes `{ k?: "a" | "b" }` for `{ k: "a" } | { k: "b" }`.
fn values(types: &mut Interner, property: &Property) -> Vec<TypeId> {
    let held = types.expand(property.ty);
    let mut values = types.members(held);
    if property.optional && !values.contains(&well_known::UNDEFINED) {
        values.push(well_known::UNDEFINED);
    }
    let split = |value: TypeId| {
        if value == well_known::BOOLEAN { vec![well_known::TRUE, well_known::FALSE] } else { vec![value] }
    };
    values.into_iter().flat_map(split).collect()
}
