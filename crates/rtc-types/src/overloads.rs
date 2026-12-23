//! Calls of a function with several signatures (007 T006, FR-002): the first one that takes as many arguments and whose
//! parameters they fit. A function without parameter types among the arguments is typed by each signature tried.

use rtc_swc::ast::{Expr, ExprOrSpread, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Signature, TypeId, well_known};

/// Why a signature does not take the arguments: the argument, its type and the parameter's.
type Misfit = (usize, TypeId, TypeId);

/// What the call being resolved gives every signature tried.
pub(crate) struct Given<'a> {
    pub args: &'a [ExprOrSpread],
    /// The type arguments written at the call.
    pub type_args: Vec<TypeId>,
    /// The type of each argument that needs no context; the error type for the others, functions and array literals.
    pub types: Vec<TypeId>,
    /// What the context expects of the result.
    pub expected: Option<TypeId>,
}

/// Whether an argument is an array literal, whose elements each signature may read as a tuple.
fn is_array_literal(expr: &Expr) -> bool {
    matches!(crate::flow::unparenthesized(expr), Expr::Array(_))
}

pub(crate) fn is_literal(expr: &Expr) -> bool {
    matches!(crate::flow::unparenthesized(expr), Expr::Array(_) | Expr::Object(_))
}

/// Whether an argument takes types from the signature: a function with a parameter of no type, or an object literal
/// that holds one.
pub(crate) fn needs_context(expr: &Expr) -> bool {
    match crate::flow::unparenthesized(expr) {
        Expr::Arrow(arrow) => arrow.params.iter().any(crate::generics::untyped),
        Expr::Fn(function) => function.function.params.iter().any(|p| crate::generics::untyped(&p.pat)),
        Expr::Object(object) => object.props.iter().any(|prop| match prop {
            PropOrSpread::Prop(prop) => match prop.as_ref() {
                Prop::KeyValue(pair) => needs_context(&pair.value),
                Prop::Method(method) => method.function.params.iter().any(|p| crate::generics::untyped(&p.pat)),
                _ => false,
            },
            PropOrSpread::Spread(_) => false,
        }),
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
        let calls: Vec<Signature> = calls.iter().map(|call| self.types.spread_params(call)).collect();
        let calls = calls.as_slice();
        let type_args = std::mem::take(&mut self.call_type_args);
        let takes = |checker: &Self, s: &Signature| checker.takes_type_arguments(&s.type_params, type_args.len());
        if let Some(at) = self.call_type_args_span.take()
            && !calls.iter().any(|s| takes(self, s))
        {
            self.report_overload_type_arguments(calls, type_args.len(), at);
            self.check_args_alone(args);
            return well_known::ERROR;
        }
        let expected = self.call_expected.take();
        if args.iter().any(|a| a.spread.is_some()) {
            let calls = calls.iter().enumerate().filter(|(_, s)| type_args.is_empty() || takes(self, s));
            let calls: Vec<(usize, &Signature)> = calls.collect();
            return self.spread_overload((span, called), &calls, args, (&type_args, expected));
        }
        let candidates: Vec<(usize, &Signature)> = calls
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                args.len() >= self.types.least_arguments(s) && s.max_args().is_none_or(|max| args.len() <= max)
            })
            .filter(|(_, s)| type_args.is_empty() || takes(self, s))
            .collect();
        if let [(index, only)] = candidates.as_slice() {
            self.ir.call(self.file, span, crate::ir::Callee::Overload(*index));
            self.call_expected = expected;
            return self.call_only(span, only, &type_args, args);
        }
        let types = args.iter().map(|a| self.type_alone(&a.expr)).collect();
        let given = Given { args, type_args, types, expected };
        if candidates.is_empty() {
            self.report_overload_arity(called, calls, args);
            return well_known::ERROR;
        }
        self.choose_overload(span, (calls, &candidates), &given)
    }

    /// The result of the call through the first of `candidates` the arguments fit, or TS2769.
    pub(crate) fn choose_overload(
        &mut self,
        span: Span,
        (calls, candidates): (&[Signature], &[(usize, &Signature)]),
        given: &Given<'_>,
    ) -> TypeId {
        let mut misfits = Vec::new();
        for (index, signature) in candidates {
            match self.try_overload(signature, given) {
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
        self.report_no_overload(span, calls, given, &misfits);
        self.failed_result(candidates, given)
    }

    /// A number of arguments no overload takes: TS2575 when some take fewer and others more, and TS2554 or TS2555 with
    /// the range of them all otherwise.
    pub(crate) fn report_overload_arity(&mut self, called: Span, calls: &[Signature], args: &[ExprOrSpread]) {
        let given = args.len();
        let min = calls.iter().map(Signature::min_args).min().unwrap_or(0);
        let max = calls.iter().map(Signature::max_args).try_fold(0, |most, max| max.map(|m| most.max(m)));
        let counts = || calls.iter().map(|call| call.params.len());
        let (below, above) = (counts().filter(|n| *n < given).max(), counts().filter(|n| *n > given).min());
        if let (Some(below), Some(above), true) = (below, above, min < given && max.is_some_and(|max| given < max)) {
            let message = format!(
                "No overload expects {given} arguments, but overloads do exist that expect either {below} or {above} arguments."
            );
            return self.report_numbered(codes::WRONG_ARITY, 2575, called, message);
        }
        self.report_arity(called, args, min, max);
    }

    /// The type of an argument that needs no context, the error type of any other.
    pub(crate) fn type_alone(&mut self, argument: &Expr) -> TypeId {
        if needs_context(argument) || is_array_literal(argument) {
            well_known::ERROR
        } else {
            self.check_expr(argument, None)
        }
    }

    /// What a call no overload takes still gives: what all of them return, when they agree.
    fn failed_result(&mut self, candidates: &[(usize, &Signature)], given: &Given<'_>) -> TypeId {
        let mut results = Vec::new();
        for (_, signature) in candidates {
            if signature.type_params.is_empty() {
                results.push(signature.ret);
                continue;
            }
            let mut types = given.types.clone();
            for (ty, arg) in types.iter_mut().zip(given.args).filter(|(_, arg)| is_array_literal(&arg.expr)) {
                *ty = self.ir.type_of(self.file, &arg.expr).unwrap_or(well_known::ERROR);
            }
            let types = &self.inferred_arguments(signature, (given.args, &types), given.expected);
            results.push(self.instantiate_call(signature, &given.type_args, types, given.expected).ret);
        }
        match results.split_first() {
            Some((first, others)) if others.iter().all(|other| other == first) => *first,
            _ => well_known::ERROR,
        }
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
                let types = checker.inferred_arguments(signature, (given.args, types), given.expected);
                checker.instantiate_call(signature, &given.type_args, &types, given.expected)
            }
        };
        let reported = self.diagnostics.len();
        let mut types = given.types.clone();
        // The type arguments that the call writes say what each literal is.
        let asked = if given.type_args.is_empty() { signature.clone() } else { instantiate(self, &types) };
        for (i, arg) in given.args.iter().enumerate().filter(|(_, a)| is_array_literal(&a.expr)) {
            let context = self.overload_parameter(&asked, i);
            let context = context.and_then(|ty| self.open_context(ty, &signature.type_params));
            types[i] = self.check_expr(&arg.expr, context);
        }
        let first = instantiate(self, &types);
        if let Some(misfit) = self.first_misfit(&first, &types) {
            self.diagnostics.truncate(reported);
            return Err(misfit);
        }
        if !given.args.iter().any(|a| needs_context(&a.expr)) {
            self.record_arguments(given.args, &types, &first);
            return Ok(first.ret);
        }
        for (i, arg) in given.args.iter().enumerate().filter(|(_, a)| needs_context(&a.expr)) {
            let context = self.overload_parameter(&first, i);
            types[i] = self.check_expr(&arg.expr, context);
        }
        let whole = instantiate(self, &types);
        match self.first_misfit(&whole, &types) {
            None => {
                self.record_arguments(given.args, &types, &whole);
                Ok(whole.ret)
            }
            Some(misfit) => {
                self.diagnostics.truncate(reported);
                Err(misfit)
            }
        }
    }

    /// Records what the parameters of `signature`, the one chosen, make of `args`, of types `types`: the type
    /// arguments of the generic functions, and the types of the literals, which are made as the parameters ask.
    fn record_arguments(&mut self, args: &[ExprOrSpread], types: &[TypeId], signature: &Signature) {
        for (i, (arg, ty)) in args.iter().zip(types).enumerate() {
            let Some(expected) = self.overload_parameter(signature, i) else { continue };
            self.record_function_value(&arg.expr, *ty, expected);
            if arg.spread.is_none() && is_literal(&arg.expr) {
                self.settle_literal(&arg.expr, expected);
            }
        }
    }

    /// Gives the literal `expr`, which fits `expected`, the types that it asks for, and says whether nothing in it is
    /// wrong. The calls inside it leave the type arguments of the one around it as they were.
    pub(crate) fn settle_literal(&mut self, expr: &Expr, expected: TypeId) -> bool {
        let reported = self.diagnostics.len();
        let (parameters, arguments) = (self.last_type_parameters.clone(), self.last_type_arguments.clone());
        self.check_against(expr, expected, expr.span(), true);
        let is_right = self.diagnostics.len() == reported;
        self.diagnostics.truncate(reported);
        (self.last_type_parameters, self.last_type_arguments) = (parameters, arguments);
        is_right
    }

    /// What `signature` takes as its argument `index`.
    pub(crate) fn overload_parameter(&mut self, signature: &Signature, index: usize) -> Option<TypeId> {
        let param = signature.params.get(index).or_else(|| signature.params.last().filter(|p| p.rest))?;
        let (rest, ty) = (param.rest, param.ty);
        Some(if rest { self.element_of(ty) } else { ty })
    }

    /// TS2769: at the argument the last overload rejects, or at the call when no parameter of it stands there.
    fn report_no_overload(&mut self, span: Span, calls: &[Signature], given: &Given<'_>, misfits: &[Misfit]) {
        // The parts of a literal that do not fit, for the last signature that says which they are.
        let mut places = misfits.last().map_or(vec![span], |(at, ..)| vec![given.args[*at].expr.span()]);
        for (at, ty, wanted) in misfits.iter().rev() {
            let parts = self.misfits(&given.args[*at].expr, *ty, *wanted);
            if !parts.is_empty() {
                places = parts.into_iter().map(|(_, _, at)| at).collect();
                break;
            }
        }
        // The functions typed by a signature are checked with the first one's types.
        if let Some(first) = calls.first() {
            let untyped = |a: &ExprOrSpread| needs_context(&a.expr) || is_array_literal(&a.expr);
            for (i, arg) in given.args.iter().enumerate().filter(|(_, a)| untyped(a)) {
                let context = first.params.get(i).map(|p| p.ty);
                self.check_expr(&arg.expr, context);
            }
        }
        for at in places {
            self.report(codes::NO_OVERLOAD, at, "No overload matches this call.".to_owned());
        }
    }
}
