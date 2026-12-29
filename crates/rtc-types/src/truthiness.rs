//! Conditions that always hold because of what they test (007 FR-001): a promise nobody awaited is TS2801, and a
//! function nobody called TS2774, unless the code the condition guards uses the same value, which shows that the test
//! asks whether it is there.

use rtc_swc::ast::{BinaryOp, Expr, Stmt};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::check_expr::entity_name;
use crate::codes;
use crate::flow::unparenthesized;
use crate::intern::{Type, TypeId, well_known};
use crate::walk::{Visit, walk_expr};

/// The code a condition guards.
#[derive(Clone, Copy)]
pub(crate) enum Guarded<'a> {
    /// The branch of an `if`.
    Stmt(&'a Stmt),
    /// The first branch of `?:`, or what follows `&&`.
    Expr(&'a Expr),
}

impl Checker {
    /// TS2801 and TS2774 at the operands of a condition already checked, whose guarded code is `guarded`.
    pub(crate) fn check_known_truthy(&mut self, test: &Expr, guarded: &[Guarded<'_>]) {
        match unparenthesized(test) {
            Expr::Bin(binary) if binary.op == BinaryOp::LogicalAnd => {
                let mut with_right = guarded.to_vec();
                with_right.push(Guarded::Expr(&binary.right));
                self.check_known_truthy(&binary.left, &with_right);
                self.check_known_truthy(&binary.right, guarded);
            }
            Expr::Bin(binary) if matches!(binary.op, BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) => {
                self.check_known_truthy(&binary.left, guarded);
                self.check_known_truthy(&binary.right, guarded);
            }
            tested => self.check_tested(tested, guarded),
        }
    }

    fn check_tested(&mut self, tested: &Expr, guarded: &[Guarded<'_>]) {
        let Some(ty) = self.ir.type_of(self.file, tested) else { return };
        let promise = self.is_always_promise(ty);
        let function = matches!(self.types.get(ty), Type::Object { calls, .. } if !calls.is_empty());
        let name = match tested {
            Expr::Ident(_) | Expr::Member(_) => entity_name(tested),
            _ => None,
        };
        // Only a name or a property read can show that a function was meant to be called.
        if !promise && (!function || name.is_none()) || self.may_be_missing(ty) {
            return;
        }
        if name.is_some_and(|name| guarded.iter().any(|code| uses(*code, &name))) {
            return;
        }
        if promise {
            let shown = self.types.display(ty);
            let message = format!("This condition will always return true since this '{shown}' is always defined.");
            self.report_numbered(codes::AWAIT_NON_PROMISE, 2801, tested.span(), message);
        } else {
            let message = "This condition will always return true since this function is always defined. Did you mean to call it instead?";
            self.report_official(2774, tested.span(), message.to_owned());
        }
    }

    /// Whether every value of `ty` is a promise; that of a type parameter is what its constraint says.
    fn is_always_promise(&mut self, ty: TypeId) -> bool {
        let known = if self.is_bare_parameter(ty) { self.constraint_of(ty) } else { ty };
        self.types
            .members(known)
            .into_iter()
            .all(|member| !self.is_bare_parameter(member) && self.awaited(member) != member)
    }

    fn may_be_missing(&self, ty: TypeId) -> bool {
        let members = self.types.members(ty);
        [well_known::NULL, well_known::UNDEFINED, well_known::ERROR].iter().any(|t| members.contains(t))
    }
}

/// Whether the code reads the value `name` (`a` or `a.b`) names.
fn uses(code: Guarded<'_>, name: &str) -> bool {
    let mut reads = Reads { name, found: false };
    match code {
        Guarded::Stmt(stmt) => reads.stmt(stmt),
        Guarded::Expr(expr) => reads.expr(expr),
    }
    reads.found
}

struct Reads<'n> {
    name: &'n str,
    found: bool,
}

impl<'a> Visit<'a> for Reads<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        let named = matches!(expr, Expr::Ident(_) | Expr::Member(_));
        self.found |= named && entity_name(expr).is_some_and(|name| name == self.name);
        walk_expr(self, expr);
    }
}
