//! A call of a union of functions: one signature that any of them answers.

use crate::binder::Checker;
use crate::intern::{Interner, Parameter, Signature, Type, TypeId, well_known};

impl Checker {
    /// A union of functions called as one: each member with one signature. It takes what every member takes, the
    /// intersection of their types at each position, and returns any of their results, telling what any of their
    /// predicates about one target tells. Those with type parameters have the same ones, which are then its own.
    pub(crate) fn union_callee(&mut self, members: &[TypeId]) -> Option<TypeId> {
        let mut signatures = Vec::new();
        for member in members {
            let callee = self.apparent_callee(*member);
            let Type::Object { calls, .. } = self.types.get(callee) else { return None };
            let [signature] = calls.as_slice() else { return None };
            // What `typeof` tells of a type parameter says nothing of how it is called beside other functions.
            if self.takes_anything(signature) && self.types.conjuncts(*member).len() > 1 {
                return None;
            }
            signatures.push(signature.clone());
        }
        let type_params = self.share_type_parameters(&mut signatures)?;
        // One that takes anything asks for nothing, and takes what the others do not.
        let (free, asking): (Vec<Signature>, Vec<Signature>) =
            signatures.iter().cloned().partition(|signature| self.takes_anything(signature));
        let params = match free.first() {
            Some(first) if !asking.is_empty() => {
                let mut params = self.union_parameters(&asking)?;
                if params.last().is_none_or(|last| !last.rest) {
                    params.extend(first.params.iter().cloned());
                }
                params
            }
            _ => self.union_parameters(&signatures)?,
        };
        let rets: Vec<TypeId> = signatures.iter().map(|s| s.ret).collect();
        let ret = self.types.union(&rets);
        let predicate = union_predicate(&signatures, &mut self.types);
        let receivers: Vec<TypeId> = signatures.iter().filter_map(|s| s.this).collect();
        let this = (!receivers.is_empty()).then(|| self.intersection(&receivers));
        let calls = vec![Signature { type_params, predicate, this, ..Signature::new(params, ret) }];
        Some(self.types.intern(Type::Object { properties: Vec::new(), calls }))
    }

    /// Whether a signature takes any arguments: `(...args: any[])`.
    fn takes_anything(&self, signature: &Signature) -> bool {
        let [Parameter { ty, rest: true, .. }] = signature.params.as_slice() else { return false };
        matches!(self.types.get(*ty), Type::Array { element: well_known::ERROR, .. })
    }

    /// Gives every generic one of `signatures` the type parameters of the first, which are returned; none when they are
    /// not as many or differ in a constraint or a default.
    fn share_type_parameters(&mut self, signatures: &mut [Signature]) -> Option<Vec<u32>> {
        let mut generic = signatures.iter_mut().filter(|s| !s.type_params.is_empty());
        let Some(first) = generic.next() else { return Some(Vec::new()) };
        let shared = first.type_params.clone();
        for signature in generic {
            let own = std::mem::take(&mut signature.type_params);
            if own.len() != shared.len() {
                return None;
            }
            let map: Vec<(u32, TypeId)> =
                own.iter().zip(&shared).map(|(own, shared)| (*own, self.types.intern(Type::Param(*shared)))).collect();
            if own.iter().zip(&shared).any(|(own, shared)| !self.is_same_parameter(*own, *shared, &map)) {
                return None;
            }
            *signature = self.types.substitute_signature(signature, &map);
        }
        Some(shared)
    }

    /// Whether two type parameters have the same constraint and default, where `map` gives those of the first the names
    /// of those of the second.
    fn is_same_parameter(&mut self, one: u32, other: u32, map: &[(u32, TypeId)]) -> bool {
        let of = |checker: &Self, param| (checker.types.constraint(param), checker.types.type_default(param));
        let (constraint, default) = of(self, one);
        let mut renamed = |ty: Option<TypeId>| ty.map(|ty| self.types.substitute(ty, map));
        let renamed = (renamed(constraint), renamed(default));
        renamed == of(self, other)
    }

    /// The parameters of `signatures` called as one, as many as the longest has; a position may be left out when none
    /// of them needs it.
    fn union_parameters(&mut self, signatures: &[Signature]) -> Option<Vec<Parameter>> {
        let longest = signatures.iter().max_by_key(|s| s.params.len())?;
        let is_even = signatures.iter().all(|s| s.params.len() == longest.params.len());
        let has_rest = signatures.iter().any(|s| s.params.iter().any(|p| p.rest));
        if has_rest && !is_even {
            return None;
        }
        let mut params = longest.params.clone();
        for (i, param) in params.iter_mut().enumerate() {
            let types: Vec<TypeId> = signatures.iter().filter_map(|s| s.params.get(i)).map(|p| p.ty).collect();
            param.ty = self.intersection(&types);
            param.optional = !param.rest && signatures.iter().all(|s| i >= s.min_args());
        }
        Some(params)
    }
}

/// The predicate of a union of signatures: when every one has a predicate about the same target, the union of
/// their types.
fn union_predicate(signatures: &[Signature], types: &mut Interner) -> Option<crate::intern::Predicate> {
    let first = signatures.first()?.predicate?;
    let mut asked = Vec::new();
    for signature in signatures {
        let predicate = signature.predicate?;
        if predicate.target != first.target || predicate.asserts != first.asserts {
            return None;
        }
        asked.push(predicate.ty?);
    }
    Some(crate::intern::Predicate { ty: Some(types.union(&asked)), ..first })
}
