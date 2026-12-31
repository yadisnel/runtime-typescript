//! Calls of a function with several signatures: the first one that takes as many arguments and whose
//! parameters they fit. A function without parameter types among the arguments is typed by each signature tried.

use rtc_swc::ast::{Expr, ExprOrSpread, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::elaborate::{value_at, written_keys};
use crate::intern::{Signature, TypeId, well_known};

/// Why a signature does not take the arguments.
struct Misfit {
    /// The argument it does not take, its type and what is asked of it.
    argument: usize,
    ty: TypeId,
    wanted: TypeId,
    /// The property of a literal that nothing asks for, when all the others fit.
    excess: Option<Span>,
}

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

/// Whether an argument is an array or an object literal, which each signature may read in its own way.
pub(crate) fn is_literal(expr: &Expr) -> bool {
    matches!(crate::flow::unparenthesized(expr), Expr::Array(_) | Expr::Object(_))
}

/// Whether an argument is a literal that needs no function of it typed first.
fn is_plain_literal(expr: &Expr) -> bool {
    is_literal(expr) && !needs_context(expr)
}

/// Whether an argument is a call, whose type arguments may come from what the signature expects.
fn is_call(expr: &Expr) -> bool {
    matches!(crate::flow::unparenthesized(expr), Expr::Call(_) | Expr::New(_))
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
        if needs_context(argument) || is_literal(argument) {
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
            for (ty, arg) in types.iter_mut().zip(given.args).filter(|(_, arg)| is_plain_literal(&arg.expr)) {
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
        self.arguments_told(given, (signature, &asked), &mut types);
        let mut first = instantiate(self, &types);
        self.convert_literals(given.args, &mut types, &first);
        if let Some(misfit) = self.type_misfit(&first, &types) {
            self.calls_in_context(given.args, &asked, &signature.type_params, &mut types);
            first = instantiate(self, &types);
            if self.type_misfit(&first, &types).is_some() {
                self.calls_alone(given.args);
                self.diagnostics.truncate(reported);
                return Err(misfit);
            }
        }
        if let Some(misfit) = self.excess_misfit(given.args, &types, &first) {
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
        self.convert_literals(given.args, &mut types, &whole);
        let misfit = self.type_misfit(&whole, &types);
        match misfit.or_else(|| self.excess_misfit(given.args, &types, &whole)) {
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

    /// Checks each literal of `given` with what its parameter of `asked` expects, where `asked` is `signature` with the
    /// type arguments that the call writes. So does it with a call when those, or the context, tell a type argument.
    fn arguments_told(
        &mut self,
        given: &Given<'_>,
        (signature, asked): (&Signature, &Signature),
        types: &mut [TypeId],
    ) {
        let told = if given.type_args.is_empty() { self.told_by_return(signature, given.expected) } else { Vec::new() };
        let is_told = !given.type_args.is_empty() || !told.is_empty();
        let reads_context = |expr: &Expr| is_plain_literal(expr) || is_told && is_call(expr) && !needs_context(expr);
        for (i, arg) in given.args.iter().enumerate().filter(|(_, a)| reads_context(&a.expr)) {
            let context = self.overload_parameter(asked, i).map(|ty| self.types.substitute(ty, &told));
            types[i] = self.in_open_context(&arg.expr, context, &signature.type_params);
        }
    }

    /// The type of `argument` where a `context` is expected, before the `type_params` of the signature are known.
    fn in_open_context(&mut self, argument: &Expr, context: Option<TypeId>, type_params: &[u32]) -> TypeId {
        let open = context.and_then(|ty| self.open_context(ty, type_params));
        self.in_open_lists(argument, (context, type_params), |checker| checker.check_expr(argument, open))
    }

    /// Checks again each call among `args`, whose type alone does not fit `signature`, with what its parameter expects:
    /// `new Map(list.map((x) => [x.id, x]))` makes tuples and not arrays.
    fn calls_in_context(
        &mut self,
        args: &[ExprOrSpread],
        signature: &Signature,
        type_params: &[u32],
        types: &mut [TypeId],
    ) {
        for (i, arg) in args.iter().enumerate().filter(|(_, a)| is_call(&a.expr)) {
            let reported = self.diagnostics.len();
            let context = self.overload_parameter(signature, i);
            types[i] = self.in_open_context(&arg.expr, context, type_params);
            // What was wrong in it alone is already said.
            let found = self.diagnostics.split_off(reported);
            let new = found.into_iter().filter(|d| !self.diagnostics.contains(d)).collect::<Vec<_>>();
            self.diagnostics.extend(new);
        }
    }

    /// Leaves the calls among `args` as they are without a context, for the next signature.
    fn calls_alone(&mut self, args: &[ExprOrSpread]) {
        for arg in args.iter().filter(|a| is_call(&a.expr)) {
            self.type_alone(&arg.expr);
        }
    }

    /// Gives the literals of `args` the types of their parameters where the values in them become what is asked for with the
    /// conversions of rt: `{ length: count }`, with an `i32`, where a `number` is.
    fn convert_literals(&mut self, args: &[ExprOrSpread], types: &mut [TypeId], signature: &Signature) {
        if !self.types.has_native() {
            return;
        }
        for (i, arg) in args.iter().enumerate().filter(|(_, arg)| arg.spread.is_none() && is_literal(&arg.expr)) {
            let Some(wanted) = self.overload_parameter(signature, i) else { continue };
            let is_settled =
                types[i] == well_known::ERROR || self.relations.would_fit(&mut self.types, types[i], wanted);
            if !is_settled && self.settle_literal(&arg.expr, wanted) {
                types[i] = wanted;
            }
        }
    }

    /// The first argument whose type `signature`, which is being tried, does not take.
    fn type_misfit(&mut self, signature: &Signature, types: &[TypeId]) -> Option<Misfit> {
        let (argument, ty, wanted) = self.misfit_by(signature, types, Self::would_fit)?;
        Some(Misfit { argument, ty, wanted, excess: None })
    }

    /// The first literal with a property that its parameter of `signature`, which takes the rest of it, does not know.
    fn excess_misfit(&mut self, args: &[ExprOrSpread], types: &[TypeId], signature: &Signature) -> Option<Misfit> {
        args.iter().zip(types).enumerate().find_map(|(argument, (arg, ty))| {
            if arg.spread.is_some() || !is_literal(&arg.expr) || *ty == well_known::ERROR {
                return None;
            }
            let wanted = self.overload_parameter(signature, argument)?;
            let excess = Some(*self.unknown_keys(&arg.expr, wanted).first()?);
            Some(Misfit { argument, ty: *ty, wanted, excess })
        })
    }

    /// The keys of the literal `expr`, and of those in it, that `wanted` does not know.
    fn unknown_keys(&mut self, expr: &Expr, wanted: TypeId) -> Vec<Span> {
        let reported = self.diagnostics.len();
        self.check_literal(expr, wanted);
        let errors = self.diagnostics.split_off(reported);
        let is_unknown = |key: &Span| {
            errors.iter().any(|e| e.code == codes::EXCESS_PROPERTY && e.start == crate::binder::offset(key.lo))
        };
        written_keys(expr).into_iter().filter(is_unknown).collect()
    }

    /// Records what the parameters of `signature`, the one chosen, make of `args`, of types `types`: the type
    /// arguments of the generic functions, the types of the literals, which are made as the parameters ask, and the
    /// tuples given as arrays.
    fn record_arguments(&mut self, args: &[ExprOrSpread], types: &[TypeId], signature: &Signature) {
        self.first_misfit(signature, types);
        for (i, (arg, ty)) in args.iter().zip(types).enumerate() {
            let Some(expected) = self.overload_parameter(signature, i) else { continue };
            self.record_function_value(&arg.expr, *ty, expected);
            if arg.spread.is_none() && is_literal(&arg.expr) {
                self.settle_literal(&arg.expr, expected);
            }
        }
    }

    /// Gives the literal `expr`, which fits `expected`, the types that it asks for, and says whether nothing in it is
    /// wrong.
    pub(crate) fn settle_literal(&mut self, expr: &Expr, expected: TypeId) -> bool {
        let reported = self.diagnostics.len();
        self.check_literal(expr, expected);
        let is_right = self.diagnostics.len() == reported;
        self.diagnostics.truncate(reported);
        is_right
    }

    /// Checks a literal against `expected`. The calls inside it leave the type arguments of the one around it as they were.
    fn check_literal(&mut self, expr: &Expr, expected: TypeId) {
        let (parameters, arguments) = (self.last_type_parameters.clone(), self.last_type_arguments.clone());
        self.check_against(expr, expected, expr.span(), true);
        (self.last_type_parameters, self.last_type_arguments) = (parameters, arguments);
    }

    /// What `signature` takes as its argument `index`.
    pub(crate) fn overload_parameter(&mut self, signature: &Signature, index: usize) -> Option<TypeId> {
        let param = signature.params.get(index).or_else(|| signature.params.last().filter(|p| p.rest))?;
        let (rest, ty) = (param.rest, param.ty);
        Some(if rest { self.element_of(ty) } else { ty })
    }

    /// Where `argument` is wrong: at the parts that do not fit, at a property that nothing asks for when what is around it
    /// is wrong as a whole, or at all of it.
    fn misfit_places(&mut self, argument: &Expr, misfit: &Misfit) -> Vec<Span> {
        let parts = self.overload_misfits(argument, misfit.ty, misfit.wanted);
        let unknown = match misfit.excess {
            Some(excess) => vec![excess],
            None if is_literal(argument) => self.unknown_keys(argument, misfit.wanted),
            None => Vec::new(),
        };
        if parts.is_empty() {
            return vec![unknown.first().copied().unwrap_or_else(|| argument.span())];
        }
        let inside = |(_, _, part): (TypeId, TypeId, Span)| {
            let value = value_at(argument, part).map_or(part, Spanned::span);
            unknown.iter().copied().find(|key| value.lo <= key.lo && key.hi <= value.hi && *key != part).unwrap_or(part)
        };
        parts.into_iter().map(inside).collect()
    }

    /// The first of `calls`, or the first one that takes the type arguments that the call writes, with them.
    fn first_overload(&mut self, calls: &[Signature], given: &Given<'_>) -> Option<Signature> {
        let written = given.type_args.len();
        let mut taken = calls.iter().filter(|call| self.takes_type_arguments(&call.type_params, written));
        let Some(signature) = taken.next().filter(|_| written > 0) else { return calls.first().cloned() };
        // One that breaks its constraint was told when the overloads were tried.
        let reported = self.diagnostics.len();
        let typed = self.instantiate_call(signature, &given.type_args, &given.types, given.expected);
        self.diagnostics.truncate(reported);
        Some(typed)
    }

    /// TS2769: at the argument the last overload rejects, or at the call when no parameter of it stands there.
    fn report_no_overload(&mut self, span: Span, calls: &[Signature], given: &Given<'_>, misfits: &[Misfit]) {
        // The parts of a literal that do not fit, or all of the argument when no part alone is wrong.
        let mut places = vec![span];
        if let Some(misfit) = misfits.last() {
            let argument = &given.args[misfit.argument].expr;
            places = self.misfit_places(argument, misfit);
        }
        // The functions typed by a signature are checked with the first one's types.
        if let Some(first) = self.first_overload(calls, given) {
            let untyped = |a: &ExprOrSpread| needs_context(&a.expr) || is_literal(&a.expr);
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
