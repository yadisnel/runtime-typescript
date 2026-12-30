//! The uses of a value of type `any` that no guard narrowed (`strict::any`): a member read, a call, a `new`, an operand
//! of arithmetic or of a comparison and what `for…of` iterates. A program cannot write the type, and the library gives
//! such values: the reason of a rejected promise, the `detail` of a mark, the chunk of a stream without a type. Where a
//! type is asked for, the value is one of it or the program throws.
//!
//! An expression with an error has this type too, and so has a name imported from a module that is not in the program.
//! The uses are reported once the program has no other error and all its modules.

use rtc_swc::ast::{BinaryOp, Callee, Expr, UnaryOp};
use rtc_swc::common::Spanned;

use crate::Diagnostic;
use crate::intern::well_known;
use crate::ir::Program;
use crate::links::Links;
use crate::strict_rules::{Rules, strip};

/// The text under the carets of a use, which an annotation of type `any` does not have.
const USE: &str = "use of a value without a type";

/// Leaves out of `found` the uses of a program that has another error, in `type_errors` or in `found`, or lacks a module
/// that one of its first `written` files imports: the rest are of the library.
pub(crate) fn keep_uses(
    found: &mut Vec<Diagnostic>,
    type_errors: &[Diagnostic],
    (program, written): (&Program, usize),
    links: &Links,
) {
    let is_use = |one: &Diagnostic| one.label == USE;
    if !found.iter().any(is_use) {
        return;
    }
    let is_whole = || {
        let modules = program.modules.iter().filter(|module| module.file < written);
        modules
            .flat_map(|module| crate::module_cycles::sources(&module.ast).map(|source| (module.file, source)))
            .all(|(file, source)| links.target(file, source).is_some())
    };
    let is_other = |one: &Diagnostic| one.file < written && !is_use(one);
    if type_errors.iter().chain(found.iter()).any(is_other) || !is_whole() {
        found.retain(|one| !is_use(one));
    }
}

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
    rules.emit_at("strict::any", span, message, USE.to_owned());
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
