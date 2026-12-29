//! The parameters that a generic type declares with one of its type parameters, where a value of another type is asked
//! for. `has(value: T)` of a `Set<F>` takes a function because of its argument, so it is compared as any type is, and
//! not as a function given to a method: a set of functions fits a set of wider ones, as in the official compiler.

use crate::intern::{Interner, Property, Signature, Type, TypeId};
use crate::relate::{Relations, callback};

impl Relations {
    /// Whether `source`, with the members `own` and the signatures `calls`, fits the members `wanted` and the signatures
    /// `asked` when those parameters are compared as any type is.
    pub(crate) fn fits_as_given(
        &mut self,
        types: &mut Interner,
        (source, own, calls): (TypeId, &[Property], &[Signature]),
        (wanted, asked): (&[Property], &[Signature]),
    ) -> bool {
        let given = self.with_given_parameters(types, (source, own), wanted);
        given.is_some_and(|given| self.object_to_object(types, &given, calls, wanted, asked))
    }

    /// The members `own` of `source`, an instance of a generic type, with the type that `wanted` gives to each of those
    /// parameters that takes it; `None` when there is none.
    fn with_given_parameters(
        &mut self,
        types: &mut Interner,
        (source, own): (TypeId, &[Property]),
        wanted: &[Property],
    ) -> Option<Vec<Property>> {
        let (generic, _) = types.reference_of(source)?;
        let body = types.generic_body(generic);
        let Type::Object { properties: declared, .. } = types.get(body).clone() else { return None };
        let given = own.iter().map(|property| {
            let named = |of: &[Property]| of.iter().find(|p| p.name == property.name).map(|p| p.ty);
            let ty = named(&declared).zip(named(wanted));
            let ty = ty.and_then(|(declared, wanted)| self.with_given(types, (declared, property.ty), wanted));
            Property { ty: ty.unwrap_or(property.ty), ..property.clone() }
        });
        let given: Vec<Property> = given.collect();
        (given != own).then_some(given)
    }

    /// The same for one function, declared as `declared` and which is an `own` in the instance.
    fn with_given(
        &mut self,
        types: &mut Interner,
        (declared, own): (TypeId, TypeId),
        wanted: TypeId,
    ) -> Option<TypeId> {
        let (declared, asked) = (callback(types, declared)?, callback(types, wanted)?);
        let Type::Object { properties, calls } = types.get(own).clone() else { return None };
        let [call] = calls.as_slice() else { return None };
        let mut given = call.clone();
        let is_method = asked.method;
        for ((parameter, declared), asked) in given.params.iter_mut().zip(&declared.params).zip(&asked.params) {
            let is_given = declared.ty != parameter.ty && callback(types, declared.ty).is_none();
            let is_one = is_given && !parameter.rest && !asked.rest;
            if is_one
                && (self.assignable(types, asked.ty, parameter.ty)
                    || is_method && self.assignable(types, parameter.ty, asked.ty))
            {
                parameter.ty = asked.ty;
            }
        }
        (given != *call).then(|| types.intern(Type::Object { properties, calls: vec![given] }))
    }
}
