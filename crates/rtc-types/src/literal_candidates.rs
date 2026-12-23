//! The object and array literals that the arguments of a call give for one type parameter (007 T006): the parameter is
//! any of them, as in the official compiler. `same({ x: [null] }, { x: [1] })` infers `{ x: null[] } | { x: number[] }`,
//! where two values of those types that are no literals would have to agree.

use rtc_swc::ast::{Expr, ExprOrSpread};

use crate::binder::Checker;
use crate::intern::{Interner, Place, Signature, Type, TypeId};

impl Checker {
    /// The type `ty` of an object or an array literal, kept for the call whose arguments are being checked.
    pub(crate) fn literal_given(&mut self, ty: TypeId) -> TypeId {
        let widened = self.types.widen(ty);
        self.declared.literals_given.extend([ty, widened]);
        ty
    }

    /// [`Self::instantiate_with_literals`] with the literals of this call apart from those of the call around it.
    pub(crate) fn instantiate_at_call(
        &mut self,
        signature: &Signature,
        given: &[TypeId],
        args: &[ExprOrSpread],
    ) -> Signature {
        let around = std::mem::take(&mut self.declared.literals_given);
        let instantiated = self.instantiate_with_literals(signature, given, args);
        self.declared.literals_given = around;
        instantiated
    }

    /// The one of two candidates of a type parameter that the other fits, or what their literals are together. A value
    /// that is no literal goes before one that is: `{}` takes nothing from it, and one that does not fit gives way.
    pub(crate) fn common_candidate(&mut self, first: TypeId, other: TypeId) -> TypeId {
        let empty = self.empty_object();
        let is_literal =
            |ty: &TypeId| self.types.members(*ty).iter().all(|part| self.declared.literals_given.contains(part));
        let (first_written, other_written) = (is_literal(&first), is_literal(&other));
        if first != other && first_written != other_written {
            let (typed, written) = if first_written { (other, first) } else { (first, other) };
            if written == empty && matches!(self.types.get(typed), Type::Object { .. } | Type::Instance { .. }) {
                return typed;
            }
        }
        // Of two literals, each lacks the properties that only the other has.
        if first != other && first_written && other_written {
            let joined = self.joined_candidates(first, other);
            let plain = self.types.union(&[first, other]);
            if let Some(joined) = joined.filter(|joined| *joined != plain) {
                return joined;
            }
        }
        if self.assignable(other, first) {
            return first;
        }
        if self.assignable(first, other) || (first_written && !other_written) {
            return other;
        }
        self.joined_candidates(first, other).unwrap_or(first)
    }

    /// The type that `first` and `other`, neither of which fits the other, give together for one type parameter when
    /// all their values are literals: each has the properties of the other as missing ones.
    fn joined_candidates(&mut self, first: TypeId, other: TypeId) -> Option<TypeId> {
        let types: Vec<TypeId> = [first, other].iter().flat_map(|ty| self.types.members(*ty)).collect();
        let is_literal = |ty: &TypeId| self.declared.literals_given.contains(ty);
        if !types.iter().all(is_literal) {
            return None;
        }
        let padded: Vec<TypeId> = types.iter().map(|ty| self.padded_literal(*ty, &types)).collect();
        self.declared.literals_given.extend(&padded);
        Some(self.types.union(&padded))
    }

    /// Whether the type `target` of a type parameter comes from other arguments than `argument`, an object literal of type
    /// `ty`: the literal is then held to it as to an annotation, so a property it does not have is TS2353.
    pub(crate) fn told_by_others(&mut self, argument: &Expr, ty: TypeId, target: TypeId) -> bool {
        if !matches!(crate::flow::unparenthesized(argument), Expr::Object(_)) {
            return false;
        }
        let own = [ty, self.types.widen(ty)];
        !self.types.members(target).into_iter().any(|member| {
            // One that lacks what another has comes from a literal too.
            let has = |types: &Interner| types.declared_properties(member).iter().any(|p| p.place == Place::Absent);
            own.contains(&member) || has(&self.types)
        })
    }

    /// The object type `ty` with the properties of the object types `others` as missing ones.
    fn padded_literal(&mut self, ty: TypeId, others: &[TypeId]) -> TypeId {
        if !matches!(self.types.get(ty), Type::Object { .. }) {
            return ty;
        }
        let mut properties = self.types.declared_properties(ty);
        let written = properties.len();
        for other in others {
            self.add_absent(&mut properties, *other);
        }
        if properties.len() == written {
            return ty;
        }
        self.types.object(properties, Vec::new())
    }
}
