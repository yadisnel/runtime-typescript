//! Calls of a function with several signatures (007 T006, FR-002): the first one that takes as many arguments and whose
//! parameters they fit. A function without parameter types among the arguments is typed by each signature tried.

use rtc_swc::ast::{Expr, ExprOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Signature, TypeId, well_known};

/// Why a signature does not take the arguments: the argument, its type and the parameter's.
type Misfit = (usize, TypeId, TypeId);

/// What the call being resolved gives every signature tried.
struct Given<'a> {
    args: &'a [ExprOrSpread],
    /// The type arguments written at the call.
    type_args: Vec<TypeId>,
    /// The type of each argument that needs no context; the error type for the others, functions and array literals.
    types: Vec<TypeId>,
    /// What the context expects of the result.
    expected: Option<TypeId>,
}

/// Whether an argument is an array literal, whose elements each signature may read as a tuple.
fn is_array_literal(expr: &Expr) -> bool {
    matches!(crate::flow::unparenthesized(expr), Expr::Array(_))
}

/// Whether an argument takes types from the signature: a function with a parameter of no type.
pub(crate) fn needs_context(expr: &Expr) -> bool {
    match crate::flow::unparenthesized(expr) {
        Expr::Arrow(arrow) => arrow.params.iter().any(crate::generics::untyped),
        Expr::Fn(function) => function.function.params.iter().any(|p| crate::generics::untyped(&p.pat)),
        _ => false,
    }
}

impl Checker {
    /// A call of a function with overloads: the first signature whose arity and parameter types the arguments fit, or
    /// `type::no-overload` (TS2769). `called` is where a call with too few arguments is reported.
    pub(crate) fn overloaded_call(
        &mut self,
        (span, called): (Span, Span),
        calls: &[Signature],
        args: &[ExprOrSpread],
    ) -> TypeId {
        let type_args = std::mem::take(&mut self.call_type_args);
        let expected = self.call_expected.take();
        let candidates: Vec<(usize, &Signature)> = calls
            .iter()
            .enumerate()
            .filter(|(_, s)| args.len() >= self.least_arguments(s) && s.max_args().is_none_or(|max| args.len() <= max))
            .filter(|(_, s)| type_args.is_empty() || s.type_params.len() >= type_args.len())
            .collect();
        let spread = args.iter().any(|a| a.spread.is_some());
        if let ([(index, only)], false) = (candidates.as_slice(), spread) {
            self.ir.call(self.file, span, crate::ir::Callee::Overload(*index));
            self.call_expected = expected;
            return self.call_only(span, only, &type_args, args);
        }
        let types = args
            .iter()
            .map(|a| {
                if needs_context(&a.expr) || is_array_literal(&a.expr) {
                    well_known::ERROR
                } else {
                    self.check_expr(&a.expr, None)
                }
            })
            .collect();
        let given = Given { args, type_args, types, expected };
        let mut misfits = Vec::new();
        for (index, signature) in &candidates {
            match self.try_overload(signature, &given) {
                Ok(ret) => {
                    if !signature.type_params.is_empty() {
                        self.record_type_arguments(span);
                    }
                    self.ir.call(self.file, span, crate::ir::Callee::Overload(*index));
                    return ret;
                }
                Err(misfit) => misfits.push(misfit),
            }
        }
        if candidates.is_empty() {
            let min = calls.iter().map(Signature::min_args).min().unwrap_or(0);
            let max = calls.iter().map(Signature::max_args).try_fold(0, |most, max| max.map(|m| most.max(m)));
            self.report_arity(called, args, min, max);
            return well_known::ERROR;
        }
        self.report_no_overload(span, calls, &given, &misfits);
        well_known::ERROR
    }

    /// The call of the only overload that takes that many arguments, checked as a function of one signature is.
    fn call_only(&mut self, span: Span, signature: &Signature, type_args: &[TypeId], args: &[ExprOrSpread]) -> TypeId {
        let inferring: Vec<bool> = signature.params.iter().map(|p| self.is_bare_parameter(p.ty)).collect();
        let signature = if signature.type_params.is_empty() {
            signature.clone()
        } else {
            let signature = self.instantiate_at_call(signature, type_args, args);
            self.record_type_arguments(span);
            signature
        };
        self.check_arguments(&signature, args, &inferring);
        signature.ret
    }

    /// The result of the call through `signature`, or the first argument it rejects, whose errors are forgotten.
    fn try_overload(&mut self, signature: &Signature, given: &Given<'_>) -> Result<TypeId, Misfit> {
        let instantiate = |checker: &mut Self, types: &[TypeId]| {
            if signature.type_params.is_empty() {
                signature.clone()
            } else {
                checker.instantiate_call(signature, &given.type_args, types, given.expected)
            }
        };
        let reported = self.diagnostics.len();
        let mut types = given.types.clone();
        for (i, arg) in given.args.iter().enumerate().filter(|(_, a)| is_array_literal(&a.expr)) {
            let context = self.overload_parameter(signature, i);
            let context = context.and_then(|ty| self.open_context(ty, &signature.type_params));
            types[i] = self.check_expr(&arg.expr, context);
        }
        let first = instantiate(self, &types);
        if let Some(misfit) = self.first_misfit(&first, &types) {
            self.diagnostics.truncate(reported);
            return Err(misfit);
        }
        if !given.args.iter().any(|a| needs_context(&a.expr)) {
            return Ok(first.ret);
        }
        for (i, arg) in given.args.iter().enumerate().filter(|(_, a)| needs_context(&a.expr)) {
            let context = self.overload_parameter(&first, i);
            types[i] = self.check_expr(&arg.expr, context);
        }
        let whole = instantiate(self, &types);
        match self.first_misfit(&whole, &types) {
            None => Ok(whole.ret),
            Some(misfit) => {
                self.diagnostics.truncate(reported);
                Err(misfit)
            }
        }
    }

    /// What `signature` takes as its argument `index`.
    fn overload_parameter(&mut self, signature: &Signature, index: usize) -> Option<TypeId> {
        let param = signature.params.get(index).or_else(|| signature.params.last().filter(|p| p.rest))?;
        let (rest, ty) = (param.rest, param.ty);
        Some(if rest { self.element_of(ty) } else { ty })
    }

    /// TS2769: at the argument the last overload rejects, or at the call when no parameter of it stands there.
    fn report_no_overload(&mut self, span: Span, calls: &[Signature], given: &Given<'_>, misfits: &[Misfit]) {
        // The functions typed by a signature are checked with the first one's types.
        if let Some(first) = calls.first() {
            let untyped = |a: &ExprOrSpread| needs_context(&a.expr) || is_array_literal(&a.expr);
            for (i, arg) in given.args.iter().enumerate().filter(|(_, a)| untyped(a)) {
                let context = first.params.get(i).map(|p| p.ty);
                self.check_expr(&arg.expr, context);
            }
        }
        let at = misfits.last().map_or(span, |(i, _, _)| given.args[*i].expr.span());
        self.report(codes::NO_OVERLOAD, at, "No overload matches this call.".to_owned());
    }
}
