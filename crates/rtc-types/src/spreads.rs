//! Spread arguments and elements: a tuple gives its elements one by one, and any other iterable an unknown number of
//! values, which only a rest parameter takes.

use rtc_swc::ast::{Expr, ExprOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Parameter, Signature, Type, TypeId};

/// What an argument of a call passes.
enum Passed<'a> {
    /// The value of an argument.
    Value(&'a Expr),
    /// An element of a spread tuple, with the place of the spread.
    Element(TypeId, Span),
    /// Any number of values of a spread iterable, with its own place and the one of the spread.
    Many(TypeId, Span, Span),
}

impl Passed<'_> {
    fn span(&self) -> Span {
        match self {
            Self::Value(expr) => expr.span(),
            Self::Element(_, at) | Self::Many(_, _, at) => *at,
        }
    }
}

impl Checker {
    /// The types of the elements of a tuple whose length is known; none for any other type.
    pub(crate) fn tuple_elements(&mut self, ty: TypeId) -> Option<Vec<TypeId>> {
        let ty = self.types.expand(ty);
        match self.types.get(ty) {
            Type::Tuple { elements, shape, .. } if shape.is_fixed() => Some(elements.clone()),
            _ => None,
        }
    }

    /// The types an argument of type `ty` passes: its own, or when it is spread those of its elements.
    pub(crate) fn passed_types(&mut self, arg: &ExprOrSpread, ty: TypeId) -> Vec<TypeId> {
        if arg.spread.is_none() {
            return vec![ty];
        }
        self.tuple_elements(ty).unwrap_or_else(|| vec![self.element_of(ty)])
    }

    /// The result of a call that spreads arguments, reported at `called` when it passes too few.
    pub(crate) fn spread_call(&mut self, called: Span, signature: &Signature, args: &[ExprOrSpread]) -> TypeId {
        let passed = self.passed(args);
        let is_counted = !passed.iter().any(|p| matches!(p, Passed::Many(..)));
        let (min, max) = (self.least_arguments(signature), signature.max_args());
        if is_counted && (passed.len() < min || max.is_some_and(|max| passed.len() > max)) {
            let at = if passed.len() < min { called } else { passed[max.unwrap_or(min)].span() };
            self.report_count(at, passed.len(), min, max);
            for value in passed {
                if let Passed::Value(expr) = value {
                    self.check_expr(expr, None);
                }
            }
            return signature.ret;
        }
        let mut failed = false;
        for (position, value) in passed.iter().enumerate() {
            let last_rest = signature.params.last().filter(|p| p.rest);
            let param = signature.params.get(position).or(last_rest);
            let reported = self.diagnostics.len();
            self.pass(value, param);
            // The official compiler reports the first argument that does not fit.
            if failed {
                let is_misfit = |d: &crate::Diagnostic| d.code == codes::NOT_ASSIGNABLE;
                let kept = self.diagnostics.split_off(reported).into_iter().filter(|d| !is_misfit(d));
                self.diagnostics.extend(kept);
            }
            failed = failed || self.diagnostics.len() > reported;
        }
        signature.ret
    }

    fn passed<'a>(&mut self, args: &'a [ExprOrSpread]) -> Vec<Passed<'a>> {
        let mut passed = Vec::new();
        for arg in args {
            let Some(dots) = arg.spread else {
                passed.push(Passed::Value(&arg.expr));
                continue;
            };
            // The official compiler reports a spread argument from its `...`.
            let at = Span { lo: dots.lo, hi: arg.expr.span().hi };
            // `...[a, b]` passes its elements one by one, as a tuple would.
            if let Expr::Array(array) = arg.expr.as_ref()
                && array.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none()))
            {
                for element in array.elems.iter().flatten() {
                    passed.push(Passed::Element(self.check_expr(&element.expr, None), at));
                }
                continue;
            }
            let spread = self.check_expr(&arg.expr, None);
            match self.tuple_elements(spread) {
                Some(elements) => passed.extend(elements.into_iter().map(|ty| Passed::Element(ty, at))),
                None => passed.push(Passed::Many(spread, arg.expr.span(), at)),
            }
        }
        passed
    }

    /// Checks a value against the parameter that takes it: TS2556 for a spread of unknown length at one that is no rest.
    fn pass(&mut self, value: &Passed<'_>, param: Option<&Parameter>) {
        match value {
            Passed::Value(expr) => {
                let target = self.param_target(param);
                self.check_against(expr, target, expr.span(), true);
            }
            Passed::Element(ty, at) => {
                let target = self.param_target(param);
                if !self.assignable(*ty, target) {
                    let message = self.not_assignable(*ty, target, true);
                    self.report(codes::NOT_ASSIGNABLE, *at, message);
                }
            }
            Passed::Many(ty, own, at) => {
                let Some(rest) = param.filter(|p| p.rest) else {
                    let message = "A spread argument must either have a tuple type or be passed to a rest parameter.";
                    self.report_official(2556, *at, message.to_owned());
                    return;
                };
                self.check_iterated(*ty, *own, false);
                let (source, target) = (self.element_of(*ty), self.element_of(rest.ty));
                if !self.assignable(source, target) {
                    let message = self.not_assignable(*ty, rest.ty, true);
                    self.report(codes::NOT_ASSIGNABLE, *at, message);
                }
            }
        }
    }
}
