//! Types under the type arguments of an instantiation. A generic body is checked once, so its types name its type
//! parameters; an [`Env`] gives each one, by name, the type it has in one instantiation.

use std::collections::BTreeSet;

use rtc_types::intern::{Interner, Signature, Type, TypeId};

/// The type arguments in force in a body, by the name of the parameter; a later one hides an earlier one.
pub type Env = Vec<(String, TypeId)>;

/// `ty` with the type parameters of `env` replaced.
pub fn apply(types: &mut Interner, ty: TypeId, env: &Env) -> TypeId {
    match replaced(types, ty, env) {
        Some(map) => apply_map(types, ty, &map),
        None => ty,
    }
}

/// The type parameters that [`apply`] replaces in `ty`, each with its type argument; none when `env` has nothing.
pub fn replaced(types: &mut Interner, ty: TypeId, env: &Env) -> Option<Vec<(u32, TypeId)>> {
    if env.is_empty() {
        return None;
    }
    let named = types.params_with(ty, |types| parameters(types, ty));
    let given = |name: &String| env.iter().rev().find(|(own, _)| own == name).map(|(_, to)| *to);
    Some(named.iter().filter_map(|(id, name)| Some((*id, given(name)?))).collect())
}

/// `ty` with the type parameters of `map` replaced, which [`replaced`] gave.
pub fn apply_map(types: &mut Interner, ty: TypeId, map: &[(u32, TypeId)]) -> TypeId {
    let ty = types.substitute(ty, map);
    types.worked_out(ty)
}

/// What the generic type `ty` stands for with its type arguments, whose types are known.
pub fn open(types: &mut Interner, ty: TypeId) -> TypeId {
    let ty = types.expand(ty);
    let ty = types.with_opened_parts(ty);
    types.worked_out(ty)
}

/// The type parameters `ty` names anywhere inside, with their names.
pub fn parameters(types: &Interner, ty: TypeId) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending = vec![ty];
    while let Some(current) = pending.pop() {
        if !seen.insert(current) {
            continue;
        }
        if let Type::Param(id) = types.get(current) {
            found.push((*id, types.display(current)));
        }
        pending.extend(parts(types, current));
    }
    found.sort();
    found
}

/// The types `ty` is made of.
pub fn parts(types: &Interner, ty: TypeId) -> Vec<TypeId> {
    match types.get(ty) {
        Type::Array { element, .. } => vec![*element],
        Type::Tuple { elements, .. } | Type::Union(elements) | Type::Intersection(elements) => elements.clone(),
        Type::Instance { args, .. } | Type::Utility { args, .. } => args.clone(),
        Type::Object { properties, calls } => {
            // The type that a guard tells may be the only place that names a type parameter.
            let told = |c: &Signature| c.predicate.and_then(|predicate| predicate.ty);
            let ends = |c: &Signature| [Some(c.ret), c.this, told(c)].into_iter().flatten();
            let signatures = calls.iter().flat_map(|c| c.params.iter().map(|p| p.ty).chain(ends(c)));
            properties.iter().map(|p| p.ty).chain(signatures).collect()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use rtc_types::intern::well_known;

    use super::*;

    #[test]
    fn a_type_asked_for_again_takes_the_arguments_of_each_environment() {
        let mut types = Interner::default();
        let param = types.intern(Type::Param(7));
        types.set_name(param, "T");
        let list = types.intern(Type::Array { element: param, readonly: false });
        let of = |types: &mut Interner, element| types.intern(Type::Array { element, readonly: false });
        let (numbers, strings) = (of(&mut types, well_known::NUMBER), of(&mut types, well_known::STRING));
        let env = |ty| vec![("T".to_owned(), ty)];
        assert_eq!(apply(&mut types, list, &env(well_known::NUMBER)), numbers);
        assert_eq!(apply(&mut types, list, &env(well_known::STRING)), strings);
        types.freeze();
        assert_eq!(apply(&mut types.clone(), list, &env(well_known::NUMBER)), numbers);
        assert_eq!(apply(&mut types, list, &vec![("U".to_owned(), well_known::NUMBER)]), list);
    }
}
