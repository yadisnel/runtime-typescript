//! Spread arguments and elements: a tuple gives its elements one by one, and any other iterable an unknown number of
//! values, which only a rest parameter takes. A spread in an object literal copies the properties of its value.

use std::collections::BTreeMap;

use rtc_swc::ast::{Expr, ExprOrSpread, ObjectLit, PropOrSpread, SpreadElement};
use rtc_swc::common::{BytePos, Span, Spanned};
use rtc_syntax::parse::FIRST;

use crate::binder::Checker;
use crate::codes;
use crate::delegation::Stepper;
use crate::intern::{Access, Parameter, Place, Property, Signature, Type, TypeId, well_known};
use crate::spread_tuples::ElementKind;

const SPREAD_OUT_OF_PLACE: &str = "A spread argument must either have a tuple type or be passed to a rest parameter.";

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
    /// TS2698 for `...value` in an object literal when `value`, whose type is `ty`, may be a primitive that is not falsy
    /// or is never an object; a falsy value beside an object spreads nothing (`...(more && { a })`).
    pub(crate) fn check_spread_type(&mut self, ty: TypeId, spread: &SpreadElement) {
        let mut given: Vec<TypeId> = Vec::new();
        for member in self.types.members(ty) {
            let known = self.known_of_parameter(member);
            given.extend(self.types.members(known));
        }
        given.retain(|member| *member != well_known::NEVER && !self.is_falsy(*member));
        if ty != well_known::ERROR && (given.is_empty() || given.iter().any(|member| self.is_primitive(*member))) {
            let at = Span { lo: spread.dot3_token.lo, hi: spread.expr.span().hi };
            self.report_official(2698, at, "Spread types may only be created from object types.".to_owned());
        }
    }

    /// What is known of `ty` when it is a type parameter with a constraint: what its constraint is.
    fn known_of_parameter(&mut self, ty: TypeId) -> TypeId {
        let Type::Param(param) = *self.types.get(ty) else { return ty };
        let bound = self.types.constraint(param).filter(|bound| *bound != well_known::UNKNOWN);
        bound.map_or(ty, |bound| self.opened(bound))
    }

    /// TS2783 at each of the `written` keys that a spread of a value of type `ty` always replaces, once for a key.
    pub(crate) fn report_replaced(&mut self, written: &mut BTreeMap<String, Span>, ty: TypeId) {
        let mut replaced: Vec<(String, Span)> = Vec::new();
        for (name, at) in written.iter() {
            if self.always_has(ty, name) {
                replaced.push((name.clone(), *at));
            }
        }
        for (name, at) in replaced {
            written.remove(&name);
            let message = format!("'{name}' is specified more than once, so this usage will be overwritten.");
            self.report_official(2783, at, message);
        }
    }

    /// Whether every value of type `ty` has the property `name`, its own or of its class.
    fn always_has(&mut self, ty: TypeId, name: &str) -> bool {
        if ty == well_known::NEVER {
            return false;
        }
        let known: Vec<TypeId> = self.types.members(ty).into_iter().map(|one| self.known_of_parameter(one)).collect();
        let members: Vec<TypeId> = known.into_iter().flat_map(|one| self.types.members(one)).collect();
        members.into_iter().all(|member| {
            let member = self.receiver(member);
            let member = self.opened(member);
            self.types.conjuncts(member).into_iter().any(|part| match self.types.get(part) {
                Type::Object { .. } => {
                    let is_there = |p: &Property| p.name == name && !p.optional && p.place != Place::Absent;
                    self.types.declared_properties(part).iter().any(is_there)
                }
                Type::Array { .. } | Type::Tuple { .. } => self.property(part, name).is_some(),
                _ => false,
            })
        })
    }

    /// The type of what `spread` adds to an object literal, which `expected` types: the whole need not be there.
    pub(crate) fn spread_value(&mut self, spread: &SpreadElement, expected: Option<TypeId>) -> TypeId {
        let ty = self.check_expr(&spread.expr, expected);
        if let Expr::Object(inner) = crate::flow::unparenthesized(&spread.expr) {
            self.ir.context(self.file, inner.span, ty);
        }
        let given = if ty == well_known::NEVER { ty } else { self.receiver(ty) };
        self.check_spread_type(given, spread);
        given
    }

    /// Whether what a value of type `ty` has is not known, so the literal that spreads it is of that type too: in each
    /// member a type parameter that stands for objects, or a type worked out from one.
    pub(crate) fn is_spread_whole(&mut self, ty: TypeId) -> bool {
        self.types.members(ty).into_iter().all(|member| {
            self.types.waits(member)
                && self.types.conjuncts(member).into_iter().all(|part| {
                    let known = self.known_of_parameter(part);
                    self.types.members(known).into_iter().all(|one| !self.is_falsy(one) && !self.is_primitive(one))
                })
        })
    }

    /// The type of an object literal with `rest` after `parts`, what it has up to the last value spread whole.
    pub(crate) fn after_spreads(&mut self, mut parts: Vec<TypeId>, rest: TypeId) -> TypeId {
        if parts.is_empty() {
            return rest;
        }
        parts.push(rest);
        parts.retain(|part| !matches!(self.types.get(*part), Type::Object { properties, .. } if properties.is_empty()));
        self.types.intersect(&parts)
    }

    /// The properties a spread of a value of type `ty` copies into an object literal: its own public ones, since methods
    /// and accessors stay on the prototype of a class, or `whole` all it has. Those some member of a union does not have
    /// are optional, and `null`, `undefined` and the primitives give none. Nothing for a type rt knows no shape of.
    pub(crate) fn copied_properties(&mut self, ty: TypeId, whole: bool) -> Option<Vec<Property>> {
        let mut copied: Vec<Vec<Property>> = Vec::new();
        for member in self.types.members(ty) {
            let member = self.receiver(member);
            let member = self.opened(member);
            if self.is_primitive(member) {
                copied.push(Vec::new());
                continue;
            }
            if !matches!(self.types.get(member), Type::Object { .. }) {
                return None;
            }
            let is_copied = |p: &Property| {
                let is_own = p.access == Access::Public && p.place != Place::Prototype;
                p.name != crate::inferred_members::CLASS && (whole || is_own)
            };
            let mut properties = self.types.declared_properties(member);
            // What a literal took from the ones beside it is not in its value.
            properties.retain(|p| p.place != Place::Absent);
            copied.push(properties.into_iter().filter(is_copied).map(Property::copied).collect());
        }
        let mut all: Vec<Property> = Vec::new();
        for property in copied.iter().flatten() {
            if all.iter().any(|known| known.name == property.name) {
                continue;
            }
            let found: Vec<&Property> = copied.iter().flatten().filter(|p| p.name == property.name).collect();
            let types: Vec<TypeId> = found.iter().map(|p| p.ty).collect();
            let optional = found.len() < copied.len() || found.iter().any(|p| p.optional);
            let ty = self.types.union(&types);
            all.push(Property { ty, optional, ..property.clone() });
        }
        Some(all)
    }

    /// `property`, copied by a spread, over the one of its name written `before` it: an optional one leaves what was
    /// there when it is missing.
    pub(crate) fn over_earlier(&mut self, before: &[Property], property: Property) -> Property {
        match before.iter().find(|p| p.name == property.name) {
            Some(earlier) if property.optional => {
                let ty = self.types.union(&[earlier.ty, property.ty]);
                Property { ty, optional: earlier.optional, ..property }
            }
            _ => property,
        }
    }

    /// An object literal whose written properties fit `target`, held whole against it when it spreads other values: what
    /// they copy must fit too.
    pub(crate) fn check_spreads(
        &mut self,
        (expr, object): (&Expr, &ObjectLit),
        target: TypeId,
        at: Span,
        argument: bool,
    ) {
        let has_spread = object.props.iter().any(|prop| matches!(prop, PropOrSpread::Spread(_)));
        if !has_spread && !self.has_hidden_member(target) {
            return;
        }
        let reported = self.diagnostics.len();
        let ty = self.check_expr(expr, Some(target));
        // Its parts were checked before: what they report again is left out.
        drop(self.diagnostics.split_off(reported));
        if !self.has_error(ty) && !self.assignable(ty, target) {
            self.report_misfit(expr, ty, target, at, argument);
        }
    }

    /// Whether a class made `ty`, with a private or protected member that no literal has.
    fn has_hidden_member(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Object { properties, .. }
            if properties.iter().any(|property| property.access != Access::Public))
    }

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
        let (min, max) = (self.types.least_arguments(signature), signature.max_args());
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
        // What a rest whose type waits takes goes together: how many each part of it has is not known.
        let whole = signature.params.len().checked_sub(1).filter(|at| self.takes_together(&signature.params[*at]));
        let mut failed = false;
        for (position, value) in passed.iter().enumerate().take(whole.unwrap_or(passed.len())) {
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
        if let Some(at) = whole {
            self.pass_together(passed.get(at..).unwrap_or_default(), signature.params[at].ty, called);
        }
        signature.ret
    }

    /// Whether `param` is a rest whose type is a type parameter or a tuple that spreads one.
    pub(crate) fn takes_together(&self, param: &Parameter) -> bool {
        param.rest && (self.takes_by_place(param.ty) || matches!(self.types.get(param.ty), Type::Param(_)))
    }

    /// Whether what a rest parameter of type `ty` takes at each place depends on how many it takes: a tuple that spreads
    /// a type parameter, or one with elements after its rest element.
    pub(crate) fn takes_by_place(&self, ty: TypeId) -> bool {
        self.is_spread_tuple(ty) || matches!(self.types.get(ty), Type::Tuple { shape, .. } if shape.ending.is_some())
    }

    /// Checks the tuple that `passed` makes against the type `rest` of the parameter that takes them all.
    fn pass_together(&mut self, passed: &[Passed<'_>], rest: TypeId, called: Span) {
        let context = self.element_of(rest);
        let mut elements = Vec::new();
        for value in passed {
            elements.push(match value {
                Passed::Value(expr) => (ElementKind::Required, self.check_expr(expr, Some(context))),
                Passed::Element(ty, _) => (ElementKind::Required, *ty),
                Passed::Many(ty, own, _) => {
                    self.check_iterated(*ty, *own, false);
                    self.check_sends_nothing(*ty, *own, Stepper::Spread, false);
                    (ElementKind::Spread, self.list_of(*ty))
                }
            });
        }
        let given = self.tuple_of(&elements);
        if let (Some(first), Some(last)) = (passed.first(), passed.last()) {
            self.record_together(Span { lo: first.span().lo, hi: last.span().hi }, given, rest);
        }
        if self.has_error(given) || self.assignable(given, rest) {
            return;
        }
        let at = match (passed.first(), passed.last()) {
            (Some(first), Some(last)) => Span { lo: first.span().lo, hi: last.span().hi },
            _ => called,
        };
        let message = self.not_assignable(given, rest, true);
        self.report(codes::NOT_ASSIGNABLE, at, message);
    }

    /// The list a spread of a value of type `ty` gives: itself, or one of what it iterates over.
    fn list_of(&mut self, ty: TypeId) -> TypeId {
        let opened = self.opened(ty);
        if self.types.waits(opened) || matches!(self.types.get(opened), Type::Array { .. } | Type::Tuple { .. }) {
            return opened;
        }
        let element = self.element_of(ty);
        self.types.intern(Type::Array { element, readonly: false })
    }

    /// The result of a call that spreads arguments through the first of `calls`, each with its number, that takes them:
    /// with several that take as many, TS2769 when they fit none.
    pub(crate) fn spread_overload(
        &mut self,
        (span, called): (Span, Span),
        calls: &[(usize, &Signature)],
        args: &[ExprOrSpread],
        (type_args, expected): (&[TypeId], Option<TypeId>),
    ) -> TypeId {
        let passed = self.passed(args);
        let taking: Vec<(usize, &Signature)> =
            calls.iter().copied().filter(|(_, call)| self.takes_count(call, &passed)).collect();
        if taking.is_empty() {
            self.report_spread_count(called, calls, &passed);
            return well_known::ERROR;
        }
        let reported = self.diagnostics.len();
        let mut wrong = Vec::new();
        for (index, call) in &taking {
            let is_generic = !call.type_params.is_empty();
            self.call_expected = expected;
            let call = if is_generic { self.instantiate_at_call(call, type_args, args) } else { (*call).clone() };
            self.call_expected = None;
            if is_generic {
                self.record_type_arguments(span);
            }
            let ret = self.spread_call(called, &call, args);
            if self.diagnostics.len() == reported || taking.len() == 1 {
                self.ir.call(self.file, span, crate::ir::Callee::Overload(*index));
                return ret;
            }
            wrong = self.diagnostics.split_off(reported);
        }
        // At what the last one does not take.
        let at = |offset: u32| BytePos(offset + FIRST);
        let at = wrong.first().map_or(span, |wrong| Span { lo: at(wrong.start), hi: at(wrong.end) });
        self.report(codes::NO_OVERLOAD, at, "No overload matches this call.".to_owned());
        well_known::ERROR
    }

    /// Whether `signature` takes as many values as `passed` gives: a spread of unknown length goes after those it asks for.
    fn takes_count(&mut self, signature: &Signature, passed: &[Passed<'_>]) -> bool {
        let (min, max) = (self.types.least_arguments(signature), signature.max_args());
        match passed.iter().position(|value| matches!(value, Passed::Many(..))) {
            Some(at) => at >= min && max.is_none(),
            None => passed.len() >= min && max.is_none_or(|max| passed.len() <= max),
        }
    }

    /// The error of a call that spreads arguments and whose number none of `calls` takes.
    fn report_spread_count(&mut self, called: Span, calls: &[(usize, &Signature)], passed: &[Passed<'_>]) {
        if let Some(Passed::Many(_, _, at)) = passed.iter().find(|value| matches!(value, Passed::Many(..))) {
            return self.report_official(2556, *at, SPREAD_OUT_OF_PLACE.to_owned());
        }
        let min = calls.iter().map(|(_, call)| call.min_args()).min().unwrap_or(0);
        let max = calls.iter().map(|(_, call)| call.max_args()).try_fold(0, |most, max| max.map(|m| most.max(m)));
        let over = max.and_then(|max| passed.get(max)).map(Passed::span);
        self.report_count(over.unwrap_or(called), passed.len(), min, max);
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

    /// Records what one of the values that the spread at `at` passes loses where a `target` is asked for.
    fn note_lost(&mut self, at: Span, ty: TypeId, target: TypeId) {
        if let Some(lost) = self.lost_in(ty, target) {
            self.ir.lost(self.file, at, Some(lost));
        }
    }

    /// Checks a value against the parameter that takes it: TS2556 for a spread of unknown length at one that is no rest.
    fn pass(&mut self, value: &Passed<'_>, param: Option<&Parameter>) {
        match value {
            Passed::Value(expr) => {
                let target = self.param_target(param);
                self.check_against(expr, target, expr.span(), true);
                self.pass_declared(expr, target);
            }
            Passed::Element(ty, at) => {
                let target = self.param_target(param);
                self.note_lost(*at, *ty, target);
                if !self.assignable(*ty, target) {
                    let message = self.not_assignable(*ty, target, true);
                    self.report(codes::NOT_ASSIGNABLE, *at, message);
                }
            }
            Passed::Many(ty, own, _) if *ty == well_known::NEVER => self.report_not_iterable(*ty, *own),
            Passed::Many(ty, own, at) => {
                let Some(rest) = param.filter(|p| p.rest) else {
                    self.report_official(2556, *at, SPREAD_OUT_OF_PLACE.to_owned());
                    self.check_iterated(*ty, *own, false);
                    self.check_sends_nothing(*ty, *own, Stepper::Spread, false);
                    return;
                };
                if !self.iterable(*ty) {
                    self.report_not_iterable(*ty, *own);
                    return;
                }
                self.check_sends_nothing(*ty, *own, Stepper::Spread, false);
                let (source, target) = (self.element_of(*ty), self.element_of(rest.ty));
                self.note_lost(*at, source, target);
                if !self.assignable(source, target) {
                    let message = self.not_assignable(*ty, rest.ty, true);
                    self.report(codes::NOT_ASSIGNABLE, *at, message);
                }
            }
        }
    }
}
