//! Assignments to what is no plain name or member (007 T005): the names and the members of a pattern, a target with a
//! `!`, the head of a `for…of`, and the operand of `++` and `--`.

use rtc_swc::ast::{Expr, ForHead, Pat, UpdateExpr};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::flow::unparenthesized;
use crate::intern::{Type, TypeId, well_known};

impl Checker {
    /// Assigns `value` to the variable or the property `target` names, as a pattern does: TS2322 at the target when it
    /// does not fit.
    pub(crate) fn assign_piece(&mut self, target: &Expr, value: TypeId) {
        let Some(own) = self.assign_through(target) else { return };
        // A `let` without an annotation takes the type of what it is assigned.
        let untyped = matches!(unparenthesized(target), Expr::Ident(ident)
            if self.lookup(&ident.sym).is_some_and(|index| self.declared.auto_lets.typed.contains_key(&index)));
        if !untyped && !self.assignable(value, own) {
            self.report_not_fitting(value, own, target.span(), false);
        }
        if let Expr::Ident(ident) = unparenthesized(target)
            && let Some(index) = self.lookup(&ident.sym)
        {
            self.forget_paths(index);
            self.mark_assigned(index);
            self.narrow_assigned(index, value);
        }
    }

    /// The type that `target`, a name, a member or either with a `!` or an assertion, is written with; none for any
    /// other expression.
    pub(crate) fn assign_through(&mut self, target: &Expr) -> Option<TypeId> {
        match unparenthesized(target) {
            Expr::Ident(ident) => Some(self.assign_name(ident)),
            Expr::Member(member) => Some(self.assign_member(member)),
            Expr::TsNonNull(inner) => self.assign_through(&inner.expr),
            Expr::TsSatisfies(satisfies) => Some(self.assign_satisfies(satisfies)),
            asserted @ (Expr::TsAs(_) | Expr::TsTypeAssertion(_)) => Some(self.assign_asserted(asserted)),
            _ => None,
        }
    }

    /// What the head of a `for…of` that declares nothing assigns at each step.
    pub(crate) fn assign_loop_head(&mut self, head: &ForHead, element: TypeId) {
        if let ForHead::Pat(pat) = head {
            self.assign_pattern(pat, element);
        }
    }

    /// Assigns each part of `ty` to the names and the members of `pat`.
    pub(crate) fn assign_pattern(&mut self, pat: &Pat, ty: TypeId) {
        self.bind_pattern(pat, ty, crate::patterns::Binding::Assigned);
    }

    /// `x++` and the like: the operand is written, so a constant (TS2588) and a readonly member (TS2540) are errors, and
    /// read, so it is a number or a `bigint` (TS2356) that is neither `null` nor `undefined`.
    pub(crate) fn update(&mut self, update: &UpdateExpr) -> TypeId {
        let read = self.check_expr(&update.arg, None);
        match unparenthesized(&update.arg) {
            Expr::Ident(ident) => {
                if let Some(index) = self.lookup(&ident.sym) {
                    self.ever_assigned.insert(index);
                    self.assign_name(ident);
                }
            }
            Expr::Member(member) if read != well_known::ERROR => {
                self.assign_member(member);
            }
            _ => {}
        }
        let read = self.defined(&update.arg, read);
        self.arithmetic_operand(read, update.arg.span())
    }

    /// The type an update of an operand of type `ty` gives.
    fn arithmetic_operand(&mut self, ty: TypeId, at: Span) -> TypeId {
        if ty == well_known::ERROR || self.assignable(ty, well_known::NUMBER) {
            return well_known::NUMBER;
        }
        if self.assignable(ty, well_known::BIGINT) {
            return well_known::BIGINT;
        }
        let members = self.types.members(ty);
        let numeric = members.iter().all(|m| {
            matches!(self.types.get(*m), Type::Number | Type::NumberLiteral(_) | Type::BigInt | Type::EnumMember { .. })
        });
        if !numeric {
            let message = "An arithmetic operand must be of type 'any', 'number', 'bigint' or an enum type.";
            self.report_official(2356, at, message.to_owned());
        }
        well_known::NUMBER
    }
}
