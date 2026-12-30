//! The uses of a value of type `any` that no guard narrowed (`strict::any`): a member read, a call, a `new`, an operand
//! of arithmetic or of a comparison and what `for…of` iterates. A program cannot write the type, and the library gives
//! such values: the reason of a rejected promise, the `detail` of a mark, the chunk of a stream without a type. Where a
//! type is asked for, the value is one of it or the program throws.

use rtc_swc::ast::{BinaryOp, Callee, Expr, UnaryOp};
use rtc_swc::common::Spanned;

use crate::intern::well_known;
use crate::strict_rules::{Rules, strip};

/// Reports what `expr` uses of type `any`.
pub(crate) fn any_rule(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Member(member) => used(rules, &member.obj),
        Expr::Call(call) => {
            if let Callee::Expr(callee) = &call.callee {
                used(rules, callee);
            }
        }
        Expr::New(new) => used(rules, &new.callee),
        Expr::Bin(binary) if asks_for_type(binary.op) => {
            used(rules, &binary.left);
            used(rules, &binary.right);
        }
        Expr::Unary(unary) if matches!(unary.op, UnaryOp::Minus | UnaryOp::Plus | UnaryOp::Tilde) => {
            used(rules, &unary.arg);
        }
        _ => {}
    }
}

/// Whether `op` works on values of some types only.
fn asks_for_type(op: BinaryOp) -> bool {
    !matches!(
        op,
        BinaryOp::EqEq
            | BinaryOp::NotEq
            | BinaryOp::EqEqEq
            | BinaryOp::NotEqEq
            | BinaryOp::LogicalAnd
            | BinaryOp::LogicalOr
            | BinaryOp::NullishCoalescing
            | BinaryOp::InstanceOf
            | BinaryOp::In
    )
}

/// Reports `value` when its type is `any`, unless what gives it is reported already.
pub(crate) fn used(rules: &mut Rules<'_>, value: &Expr) {
    let value = strip(value);
    if rules.type_of(value) != Some(well_known::ERROR) || !is_first(rules, value) {
        return;
    }
    let span = value.span();
    let message = format!("'{}' is 'any' and no guard narrows it before this use", rules.source(span));
    rules.emit_at("strict::any", span, message, "use of a value without a type".to_owned());
}

/// Whether `value` is the first part of its chain without a type, in a chain that begins in a name of the program: a
/// global that rt does not have has a diagnostic of its own.
fn is_first(rules: &Rules<'_>, value: &Expr) -> bool {
    let within = match value {
        Expr::Ident(ident) => return rules.is_bound(ident),
        Expr::Member(member) => strip(&member.obj),
        Expr::Call(call) => match &call.callee {
            Callee::Expr(callee) => strip(callee),
            Callee::Super(_) | Callee::Import(_) => return false,
        },
        Expr::New(new) => strip(&new.callee),
        _ => return false,
    };
    // What a name or a member of a known type gives.
    rules.type_of(within).is_some_and(|ty| ty != well_known::ERROR)
}
