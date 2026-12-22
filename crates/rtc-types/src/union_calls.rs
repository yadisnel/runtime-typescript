//! A call of a union of functions: one signature that any of them answers.

use crate::binder::Checker;
use crate::intern::{Interner, Parameter, Signature, Type, TypeId};

impl Checker {
    /// A union of functions called as one: each member with one signature that is not generic. It takes what every
    /// member takes, the intersection of their types at each position, and returns any of their results, telling what
    /// any of their predicates about one target tells.
    pub(crate) fn union_callee(&mut self, members: &[TypeId]) -> Option<TypeId> {
        let mut signatures = Vec::new();
        for member in members {
            let member = self.apparent_callee(*member);
            let Type::Object { calls, .. } = self.types.get(member) else { return None };
            let [signature] = calls.as_slice() else { return None };
            if !signature.type_params.is_empty() {
                return None;
            }
            signatures.push(signature.clone());
        }
        let params = self.union_parameters(&signatures)?;
        let rets: Vec<TypeId> = signatures.iter().map(|s| s.ret).collect();
        let ret = self.types.union(&rets);
        let predicate = union_predicate(&signatures, &mut self.types);
        let receivers: Vec<TypeId> = signatures.iter().filter_map(|s| s.this).collect();
        let this = (!receivers.is_empty()).then(|| self.intersection(&receivers));
        let calls = vec![Signature { predicate, this, ..Signature::new(params, ret) }];
        Some(self.types.intern(Type::Object { properties: Vec::new(), calls }))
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
