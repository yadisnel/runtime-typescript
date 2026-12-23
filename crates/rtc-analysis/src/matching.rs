//! The types that make a signature with type parameters the same as another one. The implementation of overloads may have
//! type parameters that the overload a call chooses does not, and the other way round, and no call writes them.

use std::collections::BTreeSet;

use rtc_types::intern::{Interner, Parameter, Signature, Type, TypeId};

use crate::subst::{open, parameters};

/// What each of the type parameters `params` of `generic` takes for it to be `known`: the types that the parameters of
/// `known` have in its places, and when they tell nothing, those in the result. None for one that neither tells.
pub fn matched(types: &mut Interner, params: &[u32], generic: &Signature, known: &Signature) -> Vec<Option<TypeId>> {
    let mut of_params = Match::new(types, params);
    for (position, param) in generic.params.iter().enumerate() {
        of_params.parameter(param, position, &known.params);
    }
    let taken = of_params.taken;
    let mut of_result = Match::new(types, params);
    of_result.ty(generic.ret, known.ret);
    let results = of_result.taken;
    let found = taken.into_iter().zip(results).map(|(taken, result)| if taken.is_empty() { result } else { taken });
    let found: Vec<Vec<TypeId>> = found.collect();
    let whole = |found: Vec<TypeId>| {
        let ty = types.union(&found);
        (!found.is_empty()).then(|| open(types, ty))
    };
    found.into_iter().map(whole).collect()
}

struct Match<'t> {
    types: &'t mut Interner,
    params: &'t [u32],
    /// The types found for each one.
    taken: Vec<Vec<TypeId>>,
    seen: BTreeSet<(TypeId, TypeId)>,
}

impl<'t> Match<'t> {
    fn new(types: &'t mut Interner, params: &'t [u32]) -> Self {
        Self { types, params, taken: vec![Vec::new(); params.len()], seen: BTreeSet::new() }
    }

    /// The place in the list of the type parameter that `ty` is.
    fn parameter_at(&self, ty: TypeId) -> Option<usize> {
        let Type::Param(id) = self.types.get(ty) else { return None };
        self.params.iter().position(|param| param == id)
    }

    /// Whether `ty` names one of the type parameters.
    fn names_one(&self, ty: TypeId) -> bool {
        parameters(self.types, ty).iter().any(|(id, _)| self.params.contains(id))
    }

    /// Matches `param`, the one at `position`, with what `known` has from there on.
    fn parameter(&mut self, param: &Parameter, position: usize, known: &[Parameter]) {
        if !param.rest {
            if let Some(ty) = known.get(position).or(known.last().filter(|last| last.rest)).map(|p| self.passed(p)) {
                self.ty(param.ty, ty);
            }
            return;
        }
        let element = self.passed(param);
        for (_, given) in known.iter().enumerate().filter(|(at, given)| *at >= position || given.rest) {
            let given = self.passed(given);
            self.ty(element, given);
        }
    }

    /// The type of one argument for `param`.
    fn passed(&mut self, param: &Parameter) -> TypeId {
        let list = if param.rest { self.types.expand(param.ty) } else { param.ty };
        match self.types.get(list) {
            Type::Array { element, .. } if param.rest => *element,
            _ => param.ty,
        }
    }

    /// Matches `generic` with `known`.
    fn ty(&mut self, generic: TypeId, known: TypeId) {
        if let Some(at) = self.parameter_at(generic) {
            if !self.taken[at].contains(&known) {
                self.taken[at].push(known);
            }
            return;
        }
        if generic == known || !self.names_one(generic) || !self.seen.insert((generic, known)) {
            return;
        }
        if matches!(self.types.get(generic), Type::Union(_)) {
            return self.union(generic, known);
        }
        if let (Type::Instance { generic: one, args }, Type::Instance { generic: other, args: given }) =
            (self.types.get(generic).clone(), self.types.get(known).clone())
            && one == other
        {
            return self.all(&args, &given);
        }
        let (generic, known) = (self.types.expand(generic), self.types.expand(known));
        match (self.types.get(generic).clone(), self.types.get(known).clone()) {
            (Type::Array { element, .. }, Type::Array { element: given, .. }) => self.ty(element, given),
            (Type::Array { element, .. }, Type::Tuple { elements, .. }) => {
                for given in elements {
                    self.ty(element, given);
                }
            }
            (Type::Tuple { elements, .. }, Type::Tuple { elements: given, .. }) => self.all(&elements, &given),
            (Type::Object { properties, calls }, Type::Object { properties: given, calls: given_calls }) => {
                for property in properties {
                    if let Some(same) = given.iter().find(|same| same.name == property.name) {
                        self.ty(property.ty, same.ty);
                    }
                }
                for (call, given) in calls.iter().zip(&given_calls) {
                    for (position, param) in call.params.iter().enumerate() {
                        self.parameter(param, position, &given.params);
                    }
                    self.ty(call.ret, given.ret);
                }
            }
            _ => {}
        }
    }

    fn all(&mut self, generic: &[TypeId], known: &[TypeId]) {
        for (generic, known) in generic.iter().zip(known) {
            self.ty(*generic, *known);
        }
    }

    /// Matches the members of the union `generic` with those of `known`: what is of the kind of one that only holds type
    /// parameters goes with it, and the type parameter that is a member itself takes the rest.
    fn union(&mut self, generic: TypeId, known: TypeId) {
        let members = self.types.members(generic);
        let mut rest = self.types.members(known);
        rest.retain(|given| !members.contains(given));
        let (own, holders): (Vec<TypeId>, Vec<TypeId>) =
            members.into_iter().filter(|ty| self.names_one(*ty)).partition(|ty| self.parameter_at(*ty).is_some());
        for holder in holders {
            let same: Vec<TypeId> = rest.iter().copied().filter(|given| self.is_like(holder, *given)).collect();
            rest.retain(|given| !same.contains(given));
            for given in same {
                self.ty(holder, given);
            }
        }
        if rest.is_empty() {
            return;
        }
        let rest = self.types.union(&rest);
        for own in own {
            self.ty(own, rest);
        }
    }

    /// Whether `generic`, which holds type parameters, may be `known` with some types for them.
    fn is_like(&mut self, generic: TypeId, known: TypeId) -> bool {
        if let (Type::Instance { generic: one, .. }, Type::Instance { generic: other, .. }) =
            (self.types.get(generic), self.types.get(known))
        {
            return one == other;
        }
        let (generic, known) = (self.types.expand(generic), self.types.expand(known));
        match (self.types.get(generic), self.types.get(known)) {
            (Type::Array { .. }, Type::Array { .. } | Type::Tuple { .. }) => true,
            (Type::Tuple { elements, .. }, Type::Tuple { elements: given, .. }) => elements.len() == given.len(),
            (Type::Object { properties, calls }, Type::Object { properties: given, calls: given_calls }) => {
                calls.is_empty() == given_calls.is_empty()
                    && properties.iter().all(|own| own.optional || given.iter().any(|same| same.name == own.name))
            }
            _ => false,
        }
    }
}
