//! The uses of a value of type `unknown` that no guard narrowed (`strict::unknown-use`): an operand of arithmetic or of
//! a comparison, a member read, a call, a `new`, the right side of `in` and what `for…of` iterates. The official compiler
//! rejects each of them with TS18046 for a name or a property read, and TS2571 for any other expression.

use rtc_swc::ast::Expr;
use rtc_swc::common::Spanned;

use crate::Diagnostic;
use crate::binder::{Checker, offset};
use crate::check_expr::entity_name;
use crate::intern::{TypeId, well_known};

impl Checker {
    /// `ty`, the type of `value` where it is used, or the error type for `unknown`, which is reported.
    pub(crate) fn known(&mut self, value: &Expr, ty: TypeId) -> TypeId {
        if ty != well_known::UNKNOWN {
            return ty;
        }
        let (official, subject) = match entity_name(value) {
            Some(name) => (18046, format!("'{name}'")),
            None => (2571, "the value".to_owned()),
        };
        let span = value.span();
        self.diagnostics.push(Diagnostic {
            code: "strict::unknown-use",
            file: self.file,
            start: offset(span.lo),
            end: offset(span.hi),
            message: format!("{subject} is 'unknown' and no guard narrows it before this use"),
            label: "use of an unknown value".to_owned(),
            official,
        });
        well_known::ERROR
    }
}
