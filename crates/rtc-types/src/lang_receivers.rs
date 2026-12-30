//! The values that have the members of a global of the library (019 FR-017).

use crate::intern::{Interner, Type, TypeId};
use crate::numeric::Native;

/// The global whose members a value of type `ty` has, with the type arguments of that value.
pub(crate) fn receiver(types: &mut Interner, ty: TypeId) -> Option<(&'static str, Vec<TypeId>)> {
    if let Some(value) = types.promised(ty) {
        return Some(("Promise", vec![value]));
    }
    let ty = types.expand(ty);
    match types.get(ty).clone() {
        Type::Array { element, .. } => Some(("Array", vec![element])),
        Type::String | Type::Template { .. } | Type::StringLiteral(_) => Some(("String", Vec::new())),
        Type::Number | Type::NumberLiteral(_) | Type::Native(_) => Some(("Number", Vec::new())),
        Type::Boolean | Type::BooleanLiteral(_) => Some(("Boolean", Vec::new())),
        Type::BigInt | Type::BigIntLiteral(_) => Some(("BigInt", Vec::new())),
        Type::Symbol => Some(("Symbol", Vec::new())),
        Type::EnumMember { value, .. } => receiver(types, value),
        Type::Param(param) => types.constraint(param).and_then(|constraint| receiver(types, constraint)),
        // `string & { readonly mark?: "id" }` is a string.
        Type::Intersection(parts) => parts.into_iter().find_map(|part| receiver(types, part)),
        Type::Union(_) => {
            let elements = elements_of_arrays(types, ty);
            if !elements.is_empty() {
                return Some(("Array", vec![types.union(&elements)]));
            }
            let mut present = present(types, ty).into_iter();
            let found = present.next().and_then(|first| receiver(types, first))?;
            let is_same = |ty| found.1.is_empty() && receiver(types, ty).as_ref() == Some(&found);
            present.all(is_same).then_some(found)
        }
        _ => None,
    }
}

/// The function for `name`, a member of a number, over a value of type `ty` when it is an integer of 64 bits: a `number`
/// does not hold all of them. It comes with the type of the integer. None when the function for a `number` will do.
pub(crate) fn of_long(types: &mut Interner, ty: TypeId, name: &str) -> Option<(&'static str, TypeId)> {
    let function = match name {
        "toFixed" => "toFixed$long",
        "toLocaleString" => "toLocaleString$long",
        "toString" => "toString$long",
        _ => return None,
    };
    let ty = types.expand(ty);
    let members = present(types, ty);
    let is_long = |ty: &TypeId| matches!(types.get(*ty), Type::Native(Native::I64 | Native::U64));
    let is_it = !members.is_empty() && members.iter().all(is_long);
    is_it.then(|| (function, types.union(&members)))
}

/// The types of the elements of each array that a value of type `ty` may be; none when it may be anything else that is
/// there.
pub(crate) fn elements_of_arrays(types: &mut Interner, ty: TypeId) -> Vec<TypeId> {
    let ty = types.expand(ty);
    if let Type::Param(param) = types.get(ty) {
        let constraint = types.constraint(*param);
        return constraint.map_or_else(Vec::new, |constraint| elements_of_arrays(types, constraint));
    }
    let mut elements = Vec::new();
    for member in present(types, ty) {
        let member = types.expand(member);
        let Type::Array { element, .. } = types.get(member) else { return Vec::new() };
        if !elements.contains(element) {
            elements.push(*element);
        }
    }
    elements
}

/// The members of `ty` but `undefined` and `null`, which a value has before a `?.`.
pub(crate) fn present(types: &Interner, ty: TypeId) -> Vec<TypeId> {
    let members = types.members(ty).into_iter();
    members.filter(|ty| !matches!(types.get(*ty), Type::Undefined | Type::Null)).collect()
}
