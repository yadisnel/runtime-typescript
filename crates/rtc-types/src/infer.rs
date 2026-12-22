//! Inference of expression types beyond the plain rules (007 T006, FR-002): `const` contexts, type assertions,
//! `satisfies`, non-null assertions, the types of `&&`, `||` and `??`, and the result of compound assignments.

use rtc_swc::ast::{ArrayLit, BinaryOp, Expr, ObjectLit, Prop, PropOrSpread, TsAsExpr, TsSatisfiesExpr};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Property, Type, TypeId, well_known};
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
        // A type parameter may be any member of its constraint: one that converts is enough.
        let members: Vec<TypeId> = self.compared_members(target).into_iter().filter(|m| *m != target).collect();
        let converts = self.assignable(source, wide_target)
            || self.assignable(target, wide_source)
            || members
                .into_iter()
                .any(|m| !matches!(self.types.get(m), Type::Param(_)) && self.assignable(m, wide_source));
        if !converts {
            let (s, t) = (self.types.display(wide_source), self.types.display(target));
            let message = format!(
                "Conversion of type '{s}' to type '{t}' may be a mistake because neither type sufficiently overlaps with \
                 the other. If this was intentional, convert the expression to 'unknown' first."
            );
            self.report_official(2352, span, message);
        }
        target
    }

    /// `expr satisfies T`: the expression must fit `T`, part by part for a literal, and keeps its own type.
    pub fn satisfies(&mut self, satisfies: &TsSatisfiesExpr) -> TypeId {
        let target = self.resolve(&satisfies.type_ann);
        let ty = self.check_expr(&satisfies.expr, Some(target));
        let literal = matches!(satisfies.expr.as_ref(), Expr::Object(_) | Expr::Array(_));
        if literal {
            // The elaboration names the part that does not fit; its diagnostics equal to those of the first walk
            // are dropped once the file is checked.
            self.check_against(&satisfies.expr, target, satisfies.expr.span(), false);
        } else if !self.assignable(ty, target) {
            let (s, t) = (self.types.display(ty), self.types.display(target));
            // The official compiler reports it from the `satisfies` keyword, which has no span of its own.
            let (after, before) = (satisfies.expr.span().hi, satisfies.type_ann.span().lo);
            let gap = (crate::binder::offset(after) as usize, crate::binder::offset(before) as usize);
            let keyword = self.modules[self.file].text.get(gap.0..gap.1).and_then(|between| between.find("satisfies"));
            let lo = keyword.map_or(after, |k| after + rtc_swc::common::BytePos(u32::try_from(k).unwrap_or(0)));
            let at = Span { lo, hi: satisfies.type_ann.span().hi };
            self.report_official(1360, at, format!("Type '{s}' does not satisfy the expected type '{t}'."));
        }
        ty
    }

    /// The type of `expr as const`: literals keep their literal types, arrays become readonly tuples and objects get
    /// readonly properties, recursively.
    pub fn const_context(&mut self, expr: &Expr) -> TypeId {
        let ty = match expr {
            Expr::Paren(paren) => self.const_context(&paren.expr),
            Expr::Array(array) => self.const_array(array),
            Expr::Object(object) => self.const_object(object),
            _ => self.check_expr(expr, None),
        };
        self.ir.expression(self.file, expr, ty);
        ty
    }

    /// An array literal in a const context: a readonly tuple, or a readonly array when it spreads a value whose number
    /// of elements is not known.
    fn const_array(&mut self, array: &ArrayLit) -> TypeId {
        let (mut elements, mut counted) = (Vec::new(), true);
        for item in array.elems.iter().flatten() {
            let ty = self.const_context(&item.expr);
            if item.spread.is_none() {
                elements.push(ty);
            } else if let Some(own) = self.tuple_elements(ty) {
                elements.extend(own);
            } else {
                counted = false;
                self.check_iterated(ty, item.expr.span(), false);
                elements.push(self.element_of(ty));
            }
        }
        if counted {
            return self.types.tuple(elements, true, TupleShape::default());
        }
        let element = self.types.union(&elements);
        self.types.intern(Type::Array { element, readonly: true })
    }

    /// An object literal in a const context: the literal's own type, with each property readonly and each value of
    /// a `key: value` property in a const context too.
    fn const_object(&mut self, object: &ObjectLit) -> TypeId {
        let plain = self.object_literal(object, None);
        let mut properties: Vec<Property> = match self.types.get(plain) {
            Type::Object { properties, .. } => properties.clone(),
            _ => Vec::new(),
        };
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            if let Prop::KeyValue(kv) = prop.as_ref()
                && let Some(name) = crate::classes::prop_name(&kv.key)
            {
                let ty = self.const_context(&kv.value);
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
        self.types.intern(Type::Object { properties, calls })
    }

    /// `expr!`: the type without `null` and `undefined`, which leave the empty object type of `unknown`.
    pub fn non_null(&mut self, ty: TypeId) -> TypeId {
        if ty == well_known::UNKNOWN {
            return self.empty_object();
        }
        let kept: Vec<TypeId> = self
            .types
            .members(ty)
            .into_iter()
            .filter(|m| *m != well_known::NULL && *m != well_known::UNDEFINED)
            .collect();
        self.types.union(&kept)
    }

    /// The type of `left op right` for `&&`, `||` and `??`: what the left side gives when it decides, and the right one.
    pub fn logical(&mut self, op: BinaryOp, left: TypeId, right: TypeId) -> TypeId {
        let mut kept = vec![right];
        for member in self.types.members(left) {
            kept.extend(match op {
                BinaryOp::NullishCoalescing if member == well_known::UNKNOWN => Some(self.empty_object()),
                BinaryOp::NullishCoalescing => {
                    Some(member).filter(|m| *m != well_known::NULL && *m != well_known::UNDEFINED)
                }
                BinaryOp::LogicalOr => self.truthy_part(member),
                _ => self.falsy_part(member),
            });
        }
        self.types.union(&kept)
    }

    /// The type of the falsy values of a type that is not a union, if it has any.
    fn falsy_part(&mut self, member: TypeId) -> Option<TypeId> {
        let part = match self.types.get(member) {
            Type::Boolean => return Some(well_known::FALSE),
            Type::Number => Type::NumberLiteral(0.0_f64.to_bits()),
            Type::String => Type::StringLiteral(String::new()),
            Type::BigInt | Type::Native(_) | Type::Error | Type::Unknown => return Some(member),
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
    fn is_falsy(&self, member: TypeId) -> bool {
        match self.types.get(member) {
            Type::Undefined | Type::Null | Type::Void => true,
            Type::BooleanLiteral(value) => !value,
            Type::NumberLiteral(bits) => f64::from_bits(*bits) == 0.0,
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
            BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing => self.logical(op, read, value),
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
