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

    /// What a `new` of a union of classes calls: the constructors of its members, when one signature answers for all.
    pub(crate) fn union_construct(&mut self, ty: TypeId) -> Option<TypeId> {
        let mut constructors = Vec::new();
        for member in self.members_to_construct(ty)? {
            constructors.push(match *self.types.get(member) {
                Type::Class(id) => {
                    let calls = self.classes[id as usize].constructs();
                    self.types.intern(Type::Object { properties: Vec::new(), calls })
                }
                _ => self.construct_signatures(member)?,
            });
        }
        let joined = self.types.union(&constructors);
        let is_one = !matches!(self.types.get(joined), Type::Union(_));
        (is_one || self.union_callee(&constructors).is_some()).then_some(joined)
    }

    /// Whether a `new` of a value of type `ty`, which is not a class, may be of an abstract one.
    pub(crate) fn makes_abstract(&mut self, ty: TypeId) -> bool {
        let members = self.members_to_construct(ty).unwrap_or_else(|| vec![ty]);
        members.into_iter().any(|member| match *self.types.get(member) {
            Type::Class(id) => self.classes[id as usize].is_abstract,
            _ => self.own_property(member, crate::intern::ABSTRACT_CONSTRUCT_KEY).is_some(),
        })
    }

    /// The members of a union, or of the one that a type parameter extends.
    fn members_to_construct(&mut self, ty: TypeId) -> Option<Vec<TypeId>> {
        let opened = self.types.expand(ty);
        match self.types.get(opened).clone() {
            Type::Union(members) => Some(members),
            Type::Param(param) => {
                let constraint = self.types.constraint(param).filter(|constraint| *constraint != opened)?;
                self.members_to_construct(constraint)
            }
            _ => None,
        }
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

    /// The parameters of `signatures` called as one, as many as the longest has, and one more for the rest when only a
    /// shorter one has it; a position may be left out when none of them needs it.
    fn union_parameters(&mut self, signatures: &[Signature]) -> Option<Vec<Parameter>> {
        let mut answers: Vec<&Signature> = Vec::new();
        for (at, signature) in signatures.iter().enumerate() {
            if self.answers_for_all(signatures, at) {
                answers.push(signature);
            }
        }
        // Those that answer take the same at each place that they share: the longest takes what any other does.
        if let Some(answer) = answers.into_iter().max_by_key(|s| s.max_args().unwrap_or(usize::MAX)) {
            return Some(answer.params.clone());
        }
        let most = signatures.iter().map(|s| s.params.len()).max()?;
        let longest = signatures.iter().find(|s| s.params.len() == most)?;
        let has_rest = |s: &Signature| s.params.last().is_some_and(|param| param.rest);
        let is_even = signatures.iter().all(|s| s.params.len() == most && has_rest(s) == has_rest(longest));
        let with_rest = signatures.iter().find(|s| has_rest(s));
        let mut params = longest.params.clone();
        if let Some(rest) = with_rest.filter(|_| !has_rest(longest)).and_then(|s| s.params.last()) {
            params.push(rest.clone());
        }
        let is_apart = with_rest.is_some() && !is_even;
        if is_apart && !signatures.iter().filter(|s| has_rest(s)).all(|s| self.ends_in_array(s)) {
            return None;
        }
        for (i, param) in params.iter_mut().enumerate() {
            let types: Vec<TypeId> = if is_apart {
                signatures.iter().filter_map(|s| self.taken_at(s, i)).collect()
            } else {
                signatures.iter().filter_map(|s| s.params.get(i)).map(|p| p.ty).collect()
            };
            let taken = self.intersection(&types);
            param.ty = if is_apart && param.rest {
                self.types.intern(Type::Array { element: taken, readonly: false })
            } else {
                taken
            };
            param.optional = !param.rest && signatures.iter().all(|s| i >= s.min_args());
        }
        Some(params)
    }

    /// Whether the signature at `one` answers for all: each of the others needs no more arguments and takes, at each of
    /// its places, what this one does there or nothing.
    fn answers_for_all(&mut self, signatures: &[Signature], one: usize) -> bool {
        let asked = &signatures[one];
        signatures.iter().enumerate().all(|(at, signature)| {
            at == one
                || (signature.min_args() <= asked.min_args()
                    && (0..asked.params.len()).all(|place| {
                        let (own, given) = (self.passed_at(signature, place), self.passed_at(asked, place));
                        own.zip(given).is_none_or(|(own, given)| self.assignable(given, own))
                    }))
        })
    }

    /// The type of the argument at `place` of a call of `signature`, `undefined` too where it may be left out.
    fn passed_at(&mut self, signature: &Signature, place: usize) -> Option<TypeId> {
        let is_optional = signature.params.get(place).is_some_and(|param| param.optional);
        let taken = self.taken_at(signature, place)?;
        Some(if is_optional { self.types.union(&[taken, well_known::UNDEFINED]) } else { taken })
    }

    /// Whether the last parameter of `signature` is an array.
    fn ends_in_array(&mut self, signature: &Signature) -> bool {
        let last = signature.params.last().map(|param| self.types.expand(param.ty));
        last.is_some_and(|ty| matches!(self.types.get(ty), Type::Array { .. }))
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
