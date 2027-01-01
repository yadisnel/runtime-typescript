//! Inference of expression types beyond the plain rules: `const` contexts, type assertions,
//! `satisfies`, non-null assertions, the types of `&&`, `||` and `??`, and the result of compound assignments.

use rtc_swc::ast::{ArrayLit, BinaryOp, Expr, ObjectLit, Prop, PropOrSpread, TsAsExpr, TsSatisfiesExpr};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::delegation::Stepper;
use crate::intern::{Property, Type, TypeId, well_known};
use crate::overloads::is_literal;
use crate::tuples::TupleShape;

impl Checker {
    /// `expr as T`: the expression is checked with `T` as its context, and TS2352 when neither type converts to the
    /// other.
    pub fn assertion(&mut self, assertion: &TsAsExpr) -> TypeId {
        self.cast(&assertion.expr, &assertion.type_ann, assertion.span)
    }

    /// `expr as T` or `<T>expr`: TS2352 when neither type overlaps the other; the type is `T`.
    pub fn cast(&mut self, expr: &Expr, type_ann: &rtc_swc::ast::TsType, span: Span) -> TypeId {
        let target = self.resolve(type_ann);
        let source = self.check_expr(expr, Some(target));
        let (wide_source, wide_target) = (self.types.widen(source), self.types.widen(target));
        let is_known = self.overlaps(target, wide_source);
        if !is_known && let Some((name, key, wanted)) = self.cast_excess(expr, target, false) {
            self.report_excess(&name, key, wanted);
            return target;
        }
        let converts = is_known || self.assignable(source, wide_target) || self.overlaps(source, target);
        if !converts {
            let (s, t) = (self.types.display(wide_source), self.types.display(target));
            let message = format!(
                "Conversion of type '{s}' to type '{t}' may be a mistake because neither type sufficiently overlaps with \
                 the other. If this was intentional, convert the expression to 'unknown' first."
            );
            self.report_official(2352, span, message);
        }
        // `[{}] as { n?: number }[]` makes the `{ n?: number }` that an annotation would. A literal with a property that
        // `target` does not have keeps its own type.
        if converts && is_literal(expr) && self.assignable(source, target) && !self.settle_literal(expr, target) {
            let reported = self.diagnostics.len();
            self.check_expr(expr, Some(target));
            self.diagnostics.truncate(reported);
        }
        // A cast to a member of a union takes the values of that member.
        if self.types.members(source).contains(&target) {
            self.record_any(expr, target, target);
        } else {
            self.record_any(expr, source, target);
        }
        self.record_function_value(expr, source, target);
        self.pass_declared(expr, target);
        target
    }

    /// The property of an object literal that the type asserted of it does not know, with its key and that type: only the
    /// literals inside an array literal are compared that way, the last one first.
    fn cast_excess(&mut self, expr: &Expr, target: TypeId, in_array: bool) -> Option<(String, Span, TypeId)> {
        let wanted = self.types.expand(target);
        let members: Vec<TypeId> = self.types.members(wanted).into_iter().map(|m| self.types.expand(m)).collect();
        match crate::flow::unparenthesized(expr) {
            Expr::Array(array) => {
                let elements: Vec<Option<TypeId>> = (0..array.elems.len())
                    .map(|at| members.iter().find_map(|member| self.expected_element(*member, at)))
                    .collect();
                let written = array.elems.iter().zip(elements).rev();
                let written: Vec<_> = written.filter_map(|(item, ty)| item.as_ref().zip(ty)).collect();
                written.into_iter().find_map(|(item, element)| self.cast_excess(&item.expr, element, true))
            }
            Expr::Object(object) if members.iter().all(|m| self.is_closed_object(*m)) => {
                let pairs = object.props.iter().filter_map(|prop| match prop {
                    PropOrSpread::Prop(prop) => match &**prop {
                        Prop::KeyValue(pair) => crate::classes::prop_name(&pair.key).map(|name| (name, pair)),
                        _ => None,
                    },
                    PropOrSpread::Spread(_) => None,
                });
                let pairs: Vec<_> = pairs.collect();
                for (name, pair) in &pairs {
                    let is_known = members.iter().any(|member| self.property(*member, name).is_some());
                    if in_array && !is_known {
                        return Some((name.clone(), pair.key.span(), target));
                    }
                }
                pairs.into_iter().find_map(|(name, pair)| {
                    let wanted = members.iter().find_map(|member| self.property(*member, &name))?;
                    self.cast_excess(&pair.value, wanted, in_array)
                })
            }
            _ => None,
        }
    }

    /// Whether `ty` is an object type that names all its properties.
    fn is_closed_object(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Object { properties, calls }
            if calls.is_empty() && !properties.is_empty() && !properties.iter().any(|p| crate::intern::is_index_key(&p.name)))
    }

    /// `expr satisfies T`: the expression must fit `T`, part by part for a literal, and keeps its own type.
    pub fn satisfies(&mut self, satisfies: &TsSatisfiesExpr) -> TypeId {
        let target = self.resolve(&satisfies.type_ann);
        let literal = matches!(satisfies.expr.as_ref(), Expr::Object(_) | Expr::Array(_));
        let mut ty = self.check_expr(&satisfies.expr, Some(target));
        if literal {
            // The elaboration names the part that does not fit; its diagnostics equal to those of the first walk
            // are dropped once the file is checked.
            let at = self.satisfies_keyword(satisfies);
            let reported = self.diagnostics.len();
            self.check_against(&satisfies.expr, target, at, false);
            // A property it lacks is the error; whatever else is wrong with the whole is TS1360.
            let whole = crate::binder::offset(at.lo);
            let found = self.diagnostics.split_off(reported);
            // The parts have now the types of `T`; the literal has its own.
            ty = self.check_expr(&satisfies.expr, Some(target));
            self.diagnostics.truncate(reported);
            let (unfit, kept): (Vec<_>, Vec<_>) =
                found.into_iter().partition(|d| d.start == whole && !d.message.contains("is missing"));
            self.diagnostics.extend(kept);
            if !unfit.is_empty() {
                self.report_unsatisfying(at, ty, target);
            }
        } else if !self.assignable(ty, target) {
            let at = self.satisfies_keyword(satisfies);
            if !self.explained_by_parts(&satisfies.expr, target, at) {
                self.report_unsatisfying(at, ty, target);
            }
        }
        ty
    }

    /// Whether the parts of the literal under an `as const` say, each at its place, why it does not fit.
    fn explained_by_parts(&mut self, expr: &Expr, target: TypeId, at: Span) -> bool {
        let Expr::TsConstAssertion(assertion) = expr else { return false };
        if !matches!(assertion.expr.as_ref(), Expr::Array(_) | Expr::Object(_)) {
            return false;
        }
        let ty = self.ir.type_of(self.file, &assertion.expr);
        let reported = self.diagnostics.len();
        self.check_against(&assertion.expr, target, at, false);
        if let Some(ty) = ty {
            self.ir.expression(self.file, &assertion.expr, ty);
        }
        let whole = crate::binder::offset(at.lo);
        let found = self.diagnostics.split_off(reported);
        self.diagnostics.extend(found.into_iter().filter(|error| error.start != whole));
        self.diagnostics.len() > reported
    }

    fn report_unsatisfying(&mut self, at: Span, ty: TypeId, target: TypeId) {
        let (s, t) = (self.types.display(ty), self.types.display(target));
        self.report_official(1360, at, format!("Type '{s}' does not satisfy the expected type '{t}'."));
    }

    /// From the `satisfies` keyword, which has no span of its own, to the end of the type: where the official compiler
    /// reports a value that does not fit.
    fn satisfies_keyword(&self, satisfies: &TsSatisfiesExpr) -> Span {
        let (after, before) = (satisfies.expr.span().hi, satisfies.type_ann.span().lo);
        let gap = (crate::binder::offset(after) as usize, crate::binder::offset(before) as usize);
        let keyword = self.modules[self.file].text.get(gap.0..gap.1).and_then(|between| between.find("satisfies"));
        let lo = keyword.map_or(after, |k| after + rtc_swc::common::BytePos(u32::try_from(k).unwrap_or(0)));
        Span { lo, hi: satisfies.type_ann.span().hi }
    }

    /// The type of `expr as const`: literals keep their literal types, arrays become readonly tuples and objects get
    /// readonly properties, recursively. An array where `expected` asks for one that may change is not readonly.
    pub fn const_context(&mut self, expr: &Expr, expected: Option<TypeId>) -> TypeId {
        let ty = match expr {
            Expr::Paren(paren) => self.const_context(&paren.expr, expected),
            Expr::Array(array) => self.const_array(array, expected),
            Expr::Object(object) => self.const_object(object, expected),
            // In a const context a template has its template type, as where a literal is expected.
            Expr::Tpl(_) => {
                let literal = self.types.intern(Type::StringLiteral(String::new()));
                self.check_expr(expr, Some(literal))
            }
            _ => self.check_expr(expr, expected),
        };
        self.ir.expression(self.file, expr, ty);
        ty
    }

    /// An array literal in a const context: a readonly tuple, or a readonly array when it spreads a value whose number
    /// of elements is not known.
    fn const_array(&mut self, array: &ArrayLit, expected: Option<TypeId>) -> TypeId {
        let expected = expected.map(|ty| self.types.expand(ty));
        let readonly = !expected.is_some_and(|ty| self.asks_for_mutable(ty));
        let (mut elements, mut counted) = (Vec::new(), true);
        for (at, item) in array.elems.iter().enumerate() {
            let Some(item) = item else { continue };
            let wanted = expected.and_then(|ty| self.expected_element(ty, at));
            let ty = self.const_context(&item.expr, wanted);
            if item.spread.is_none() {
                elements.push(ty);
            } else if let Some(own) = self.tuple_elements(ty) {
                elements.extend(own);
            } else {
                counted = false;
                self.check_iterated(ty, item.expr.span(), false);
                self.check_sends_nothing(ty, item.expr.span(), Stepper::Spread, false);
                elements.push(self.element_of(ty));
            }
        }
        if counted {
            return self.types.tuple(elements, readonly, TupleShape::default());
        }
        let element = self.types.union(&elements);
        self.types.intern(Type::Array { element, readonly })
    }

    /// Whether `ty` is, or one of its members is, an array or a tuple that may change.
    fn asks_for_mutable(&self, ty: TypeId) -> bool {
        self.types.members(ty).into_iter().any(|member| {
            matches!(self.types.get(member), Type::Array { readonly: false, .. } | Type::Tuple { readonly: false, .. })
        })
    }

    /// An object literal in a const context: the literal's own type, with each property readonly and each value of
    /// a `key: value` property in a const context too.
    fn const_object(&mut self, object: &ObjectLit, expected: Option<TypeId>) -> TypeId {
        let plain = self.object_literal(object, expected);
        let mut properties: Vec<Property> = match self.types.get(plain) {
            Type::Object { properties, .. } => properties.clone(),
            _ => Vec::new(),
        };
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            if let Prop::KeyValue(kv) = prop.as_ref()
                && let Some(name) = crate::classes::prop_name(&kv.key)
            {
                let wanted = expected.and_then(|ty| self.contextual_property(ty, &name));
                let ty = self.const_context(&kv.value, wanted);
                if let Some(property) = properties.iter_mut().find(|p| p.name == name) {
                    property.ty = ty;
                }
            }
        }
        for property in &mut properties {
            property.readonly = true;
        }
        let calls = match self.types.get(plain) {
            Type::Object { calls, .. } => calls.clone(),
            _ => Vec::new(),
        };
        self.types.object_like(plain, Type::Object { properties, calls })
    }

    /// `expr!`: the type without `null` and `undefined`, which leave the empty object type of `unknown`
    /// and `T & {}` of a type parameter that may be one of them.
    pub fn non_null(&mut self, ty: TypeId) -> TypeId {
        if ty == well_known::UNKNOWN {
            return self.empty_object();
        }
        let nullish = [well_known::NULL, well_known::UNDEFINED];
        let mut kept = Vec::new();
        let members = self.types.members(ty);
        for member in members.iter().copied() {
            // A type that waits for a type parameter is what is known of it when that may be nothing.
            let known = self.types.members(self.read_as(member));
            if known.iter().any(|m| nullish.contains(m)) {
                kept.extend(known.into_iter().filter(|m| !nullish.contains(m)));
            } else if !self.types.conjuncts(member).iter().any(|part| nullish.contains(part)) {
                kept.push(member);
            }
        }
        // Most types have neither, and the union of the addresses of a large application has thousands of members.
        let kept = if kept == members { ty } else { self.types.union(&kept) };
        self.present(kept)
    }

    /// The type of `left op right` for `&&`, `||` and `??`: what the left side gives when it decides, and the right one.
    pub fn logical(&mut self, op: BinaryOp, left: TypeId, right: TypeId) -> TypeId {
        // The right operand is never read when the left one cannot let it.
        if op == BinaryOp::LogicalOr && self.types.members(left).iter().all(|m| self.is_always_truthy(*m)) {
            return left;
        }
        let is_or = op == BinaryOp::LogicalOr;
        let kept = if op == BinaryOp::NullishCoalescing {
            self.non_null(left)
        } else {
            let members = self.types.members(left).into_iter();
            let parts = members.filter_map(|m| if is_or { self.truthy_part(m) } else { self.falsy_part(m) });
            let parts: Vec<TypeId> = parts.collect();
            let kept = self.types.union(&parts);
            if is_or { self.present(kept) } else { kept }
        };
        self.types.union(&[right, kept])
    }

    /// Whether a type that is not a union has no falsy value for certain.
    fn is_always_truthy(&self, member: TypeId) -> bool {
        matches!(self.types.get(member), Type::Symbol)
    }

    /// The type of the falsy values of a type that is not a union, if it has any.
    fn falsy_part(&mut self, member: TypeId) -> Option<TypeId> {
        let part = match self.types.get(member) {
            Type::Boolean => return Some(well_known::FALSE),
            Type::Number => Type::NumberLiteral(0.0_f64.to_bits()),
            Type::String => Type::StringLiteral(String::new()),
            Type::BigInt => Type::BigIntLiteral("0".to_owned()),
            Type::Native(_) | Type::Error | Type::Unknown => return Some(member),
            _ => return Some(member).filter(|m| self.is_falsy(*m)),
        };
        Some(self.types.intern(part))
    }

    /// The type of the truthy values of a type that is not a union, if it has any; a falsy part without a type of its
    /// own, such as the empty string of `string`, stays.
    fn truthy_part(&mut self, member: TypeId) -> Option<TypeId> {
        match member {
            well_known::BOOLEAN => Some(well_known::TRUE),
            well_known::UNKNOWN => Some(self.empty_object()),
            _ => Some(member).filter(|m| !self.is_falsy(*m)),
        }
    }

    /// Whether every value of the type is falsy.
    pub(crate) fn is_falsy(&self, member: TypeId) -> bool {
        match self.types.get(member) {
            Type::Undefined | Type::Null | Type::Void => true,
            Type::BooleanLiteral(value) => !value,
            Type::NumberLiteral(bits) => f64::from_bits(*bits) == 0.0,
            Type::BigIntLiteral(digits) => digits == "0",
            Type::StringLiteral(text) => text.is_empty(),
            _ => false,
        }
    }

    /// `target op= value`, which reads a `read` from the target: the result's type, and TS2322 at the target when it does
    /// not fit `target`.
    pub fn compound(
        &mut self,
        assign: &rtc_swc::ast::AssignExpr,
        (read, target): (TypeId, TypeId),
        value: TypeId,
    ) -> TypeId {
        use crate::arithmetic::{Operand, Operation};
        let at = assign.left.span();
        let Some(op) = crate::arithmetic::of_assignment(assign.op) else { return value };
        let value = self.taken_beside(&assign.right, value, target);
        let result = match op {
            BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing => {
                // What `&&=` gives beside the value is no array, but what was there and counts as false.
                let beside = if op == BinaryOp::LogicalAnd { &[][..] } else { &[read][..] };
                let value = self.beside_arrays((&assign.right, value), beside);
                self.logical(op, read, value)
            }
            _ => {
                let operation = Operation { op, assigns: true, at: assign.span };
                self.operate(operation, Operand { ty: read, at }, Operand { ty: value, at: assign.right.span() })
            }
        };
        if !self.assignable(result, target) && !self.report_narrowing(result, target, at) {
            let (s, t) = (self.types.display(result), self.types.display(target));
            self.report(codes::NOT_ASSIGNABLE, at, format!("Type '{s}' is not assignable to type '{t}'."));
        }
        result
    }
}
