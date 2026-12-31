//! The uses of a value of type `any` that no guard narrowed (`strict::any`): a member read, a call, a `new`, an operand
//! of arithmetic or of a comparison and what `for…of` iterates. A program cannot write the type, and the library gives
//! such values: the reason of a rejected promise, the `detail` of a mark, the chunk of a stream without a type. Where a
//! type is asked for, the value is one of it or the program throws.
//!
//! An expression with an error has this type too, and so has a name imported from a module that is not in the program.
//! The uses are reported once the program has no other error and all its modules. So are the values with an `any` inside
//! another type (`any_lost.rs`).

use rtc_swc::ast::{AssignExpr, AssignOp, AssignTarget, BinaryOp, Callee, Expr, SimpleAssignTarget, UnaryOp};
use rtc_swc::common::Spanned;

use crate::Diagnostic;
use crate::any_lost::is_asked;
use crate::binder::{Checker, offset};
use crate::intern::{Signature, Type, TypeId, well_known};
use crate::ir::{AnyTaken, Lost, LostKind, Program};
use crate::links::Links;
use crate::strict_rules::{Rules, strip};

/// The text under the carets of a use, which an annotation of type `any` does not have.
const USE: &str = "use of a value without a type";

/// The one under a value whose type has an `any` inside.
const LOST: &str = "holds a value without a type";

/// Leaves out of `found` the uses of a program that has another error, in `type_errors` or in `found`, or lacks a module
/// that one of its first `written` files imports: the rest are of the library.
pub(crate) fn keep_uses(
    found: &mut Vec<Diagnostic>,
    type_errors: &[Diagnostic],
    (program, written): (&Program, usize),
    links: &Links,
) {
    found.extend(program.lost().into_iter().filter(|(file, ..)| *file < written).map(|lost| told(program, lost)));
    let is_use = |one: &Diagnostic| one.label == USE || one.label == LOST;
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

/// The diagnostic of what is lost at `span` in `file`.
fn told(program: &Program, (file, span, Lost { kind, from, to }): (usize, rtc_swc::common::Span, Lost)) -> Diagnostic {
    let shown = |ty: TypeId| program.types.name(ty).map_or_else(|| program.types.display(ty), str::to_owned);
    let (start, end, official) = (offset(span.lo), offset(span.hi), 0);
    if kind == LostKind::Tuple {
        let message = "an array that can be written does not take a tuple".to_owned();
        let label = format!("'{}' given as '{}'", shown(from), shown(to));
        return Diagnostic { code: "strict::tuple-as-array", file, start, end, message, label, official };
    }
    if kind == LostKind::Callable {
        let is_class = matches!(program.types.get(from), Type::Class(_));
        let (code, what) =
            if is_class { ("strict::class-value", "a class") } else { ("strict::function-constant", "a function") };
        let message = format!("{what} is code, and no object with these properties");
        let label = format!("'{}' given as '{}'", shown(from), shown(to));
        return Diagnostic { code, file, start, end, message, label, official };
    }
    let message = if from == well_known::ERROR {
        format!("a value of type 'any' cannot be checked to be of type '{}'", shown(to))
    } else {
        format!("type '{}' has an 'any' where type '{}' has another type", shown(from), shown(to))
    };
    Diagnostic { code: "strict::any", file, start, end, message, label: LOST.to_owned(), official }
}

impl Checker {
    /// Records what `expr`, of type `ty`, takes from `any` to another type where a `target` is asked for: the lowering
    /// asks the value there.
    pub(crate) fn record_any(&mut self, expr: &Expr, ty: TypeId, target: TypeId) {
        if ty == well_known::ERROR {
            let is_told = !is_asked(target) || self.is_checkable(target);
            self.ir.any_taken(self.file, expr, (is_told && is_asked(target)).then_some(AnyTaken::Value(target)));
            let lost = Lost { kind: LostKind::Any, from: ty, to: target };
            self.ir.lost(self.file, expr.span(), (!is_told).then_some(lost));
            return;
        }
        let (taken, is_lost) = match (self.function_alone(ty), self.function_alone(target)) {
            (Some(own), Some(asked)) => (self.any_parameters(&own, &asked), self.loses_result(&own, &asked)),
            _ => (Some(Vec::new()), self.loses_any(ty, target)),
        };
        let lost = if is_lost || taken.is_none() {
            Some(Lost { kind: LostKind::Any, from: ty, to: target })
        } else {
            self.tuple_lost_of(expr, ty, target)
        };
        self.ir.lost(self.file, expr.span(), lost);
        let taken = taken.filter(|asked| !asked.is_empty()).map(AnyTaken::Parameters);
        self.ir.any_taken(self.file, expr, taken);
    }

    /// The same for what a function returns or yields, of type `ty`, which is an `awaited` once it is waited for.
    pub(crate) fn record_awaited(&mut self, expr: &Expr, (ty, awaited): (TypeId, TypeId), target: TypeId) {
        if ty == awaited {
            self.record_any(expr, ty, target);
        } else {
            self.ir.any_taken(self.file, expr, None);
            self.record_lost(expr.span(), awaited, target);
        }
    }

    /// The signature of a type that is one function without properties nor type parameters.
    fn function_alone(&mut self, ty: TypeId) -> Option<Signature> {
        self.lone_function(ty).filter(|signature| signature.type_params.is_empty())
    }

    /// The parameters of a function `own` that get an `any` when it is called as an `asked`; none when one of them gets
    /// what cannot be checked.
    fn any_parameters(&mut self, own: &Signature, asked: &Signature) -> Option<Vec<(usize, TypeId)>> {
        let both = own.params.iter().zip(&asked.params).enumerate();
        let given = both
            .filter(|(_, (own, asked))| asked.ty == well_known::ERROR && !asked.rest && !own.rest && is_asked(own.ty));
        let given: Vec<(usize, TypeId)> = given.map(|(at, (own, _))| (at, own.ty)).collect();
        given.iter().all(|(_, ty)| self.is_checkable(*ty)).then_some(given)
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
        Expr::Assign(assign) => assigned(rules, assign),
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

/// Reports the operands of an arithmetic `target op= value`.
fn assigned(rules: &mut Rules<'_>, assign: &AssignExpr) {
    let any_kind = [AssignOp::Assign, AssignOp::AndAssign, AssignOp::OrAssign, AssignOp::NullishAssign];
    if any_kind.contains(&assign.op) {
        return;
    }
    used(rules, &assign.right);
    if let AssignTarget::Simple(SimpleAssignTarget::Ident(name)) = &assign.left {
        used(rules, &Expr::Ident(name.id.clone()));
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
