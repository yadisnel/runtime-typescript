//! What `a === b` tells of the names it compares, as the official compiler narrows them: by a literal, `null` or
//! `undefined`, and by the type of the other operand.

use rtc_swc::ast::{Expr, Lit};

use crate::binder::Checker;
use crate::flow::{Fact, is_undefined};
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::optional_chains::is_chain;

impl Checker {
    /// What `left === right` (or `!==` when not `equal`, `loose` for `==` and `!=`) tells of each operand that is a name.
    pub(crate) fn value_equality(&mut self, left: &Expr, right: &Expr, equal: bool, loose: bool) -> Vec<Fact> {
        let about = [(left, right), (right, left)];
        about.into_iter().filter_map(|(name, other)| self.equal_to(name, other, equal, loose)).collect()
    }

    /// What `name` may hold when it equals `other`, or when it does not.
    fn equal_to(&mut self, name: &Expr, other: &Expr, equal: bool, loose: bool) -> Option<Fact> {
        let (symbol, ty) = self.reference(name)?;
        let unit = if is_undefined(other) {
            Some(well_known::UNDEFINED)
        } else if let Expr::Lit(Lit::Null(_)) = other {
            Some(well_known::NULL)
        } else {
            self.unit_value(other)
        };
        let Some(value) = unit else {
            let other = self.ir.type_of(self.file, other).filter(|_| equal)?;
            return self.equal_to_type(ty, other, loose).map(|kept| (symbol, kept));
        };
        // The chain may be what stopped: nothing is known of the property.
        if equal && value == well_known::UNDEFINED && is_chain(name) && !self.types.members(ty).contains(&value) {
            return None;
        }
        let kept = if equal { self.equal_to_unit(ty, value, loose) } else { self.other_than(ty, value, loose) };
        Some((symbol, kept))
    }

    /// What is left of `ty` when it equals `value`, a literal, `null` or `undefined`.
    fn equal_to_unit(&mut self, ty: TypeId, value: TypeId, loose: bool) -> TypeId {
        let nullish = value == well_known::NULL || value == well_known::UNDEFINED;
        if loose && nullish {
            return self.filter(ty, |types, m| {
                types
                    .conjuncts(m)
                    .iter()
                    .any(|part| matches!(types.get(*part), Type::Null | Type::Undefined | Type::Param(_)))
            });
        }
        if let Some(open) = self.open_equal_to(ty, value) {
            return open;
        }
        if self.types.members(ty).contains(&value) || self.assignable(value, ty) {
            return value;
        }
        if nullish {
            // A value of a type without it is never equal to it; what the type is may not be known yet.
            let open = |t: &Type| {
                matches!(t, Type::Unknown | Type::Error | Type::Void | Type::Param(_) | Type::Utility { .. })
            };
            let members = self.types.members(ty);
            return if members.iter().any(|m| open(self.types.get(*m))) { value } else { well_known::NEVER };
        }
        if ty == well_known::ERROR { ty } else { self.comparable_part(ty, value, loose) }
    }

    /// What is left of `ty` when it equals a value of the type `other`: the members that may be one, a `string` as the
    /// literals that `other` has. `None` where nothing is known of one of them.
    fn equal_to_type(&mut self, ty: TypeId, other: TypeId, loose: bool) -> Option<TypeId> {
        let unknown = [well_known::ERROR, well_known::UNKNOWN, well_known::NEVER];
        if ty == well_known::ERROR
            || unknown.contains(&other)
            || self.waits_for_parameter(ty)
            || self.waits_for_parameter(other)
        {
            return None;
        }
        if ty == well_known::UNKNOWN {
            let is_one = self.types.members(other).len() == 1 && self.is_primitive(other);
            return (!loose && is_one).then_some(other);
        }
        let kept = self.comparable_part(ty, other, loose);
        let kept: Vec<TypeId> =
            self.types.members(kept).into_iter().flat_map(|member| self.spelled_by(member, other)).collect();
        let kept = self.types.union(&kept);
        (kept != ty).then_some(kept)
    }

    /// The literals of the kind of `member` that `other` has, when it has no other value of that kind; or `member`.
    fn spelled_by(&mut self, member: TypeId, other: TypeId) -> Vec<TypeId> {
        if ![well_known::STRING, well_known::NUMBER, well_known::BIGINT].contains(&member) {
            return vec![member];
        }
        let of_kind: Vec<TypeId> =
            self.types.members(other).into_iter().filter(|part| self.assignable(*part, member)).collect();
        let are_literals = !of_kind.is_empty() && of_kind.iter().all(|part| self.is_unit(*part));
        if are_literals { of_kind } else { vec![member] }
    }

    /// Whether a member of `ty` is, or has among its parts, a type parameter or a type that waits for one.
    fn waits_for_parameter(&self, ty: TypeId) -> bool {
        let waits = |part: &TypeId| matches!(self.types.get(*part), Type::Param(_) | Type::Utility { .. });
        self.types.members(ty).into_iter().any(|member| self.types.conjuncts(member).iter().any(waits))
    }

    /// The members of `ty` that may be a value of the type `other`; `loose` for `==`, which converts the primitives.
    fn comparable_part(&mut self, ty: TypeId, other: TypeId, loose: bool) -> TypeId {
        let converted = [well_known::STRING, well_known::NUMBER, well_known::BOOLEAN];
        let primitives = [well_known::STRING, well_known::NUMBER, well_known::TRUE, well_known::FALSE];
        let converts = loose && converted.contains(&other);
        let mut kept = Vec::new();
        for member in self.split(ty) {
            let is_converted = converts && primitives.contains(&member);
            if is_converted || self.overlaps(member, other) || self.overlaps(other, member) {
                kept.push(member);
            }
        }
        self.types.union(&kept)
    }

    /// What is left of `ty` when it does not equal `value`.
    fn other_than(&mut self, ty: TypeId, value: TypeId, loose: bool) -> TypeId {
        if value != well_known::NULL && value != well_known::UNDEFINED {
            // A regular expression has the type of every other one: what differs from it may still be one.
            return if self.is_unit(value) { self.filter(ty, |_, m| m != value) } else { ty };
        }
        let ty = self.spelled_out(ty);
        let other = |m| loose && (m == well_known::NULL || m == well_known::UNDEFINED);
        let kept = self.filter(ty, |types, m| !types.conjuncts(m).iter().any(|part| *part == value || other(*part)));
        if loose { self.present(kept) } else { self.without_one(ty, kept, value) }
    }

    /// What is left of `ty` when it equals `value`, where a type parameter in it may: the parameter and the value
    /// at once when its constraint is a union, which the value chooses from, and the parameter alone otherwise.
    fn open_equal_to(&mut self, ty: TypeId, value: TypeId) -> Option<TypeId> {
        let members = self.types.members(ty);
        let is_open =
            |m: &TypeId| self.types.conjuncts(*m).iter().any(|p| matches!(self.types.get(*p), Type::Param(_)));
        if !members.iter().any(is_open) {
            return None;
        }
        let chooses = |types: &Interner, m: TypeId| match types.get(m) {
            Type::Param(param) => types.constraint(*param).is_some_and(|c| types.members(c).len() > 1),
            _ => true,
        };
        let met = |m| if chooses(&self.types, m) { self.types.intersect(&[m, value]) } else { m };
        let kept: Vec<TypeId> = members.into_iter().map(met).collect();
        let kept = self.types.union(&kept);
        (kept != well_known::NEVER).then_some(kept)
    }
}
