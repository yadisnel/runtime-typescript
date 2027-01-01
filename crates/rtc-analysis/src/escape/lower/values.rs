//! What makes a value out of others: the literals of objects, the operators and the elements of JSX.

use rtc_swc::ast::{
    AssignOp, AssignTarget, BinaryOp, Expr, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXExpr,
    ObjectLit, Prop, PropOrSpread, SimpleAssignTarget,
};
use rtc_types::intern::{Type, TypeId, well_known};

use crate::escape::graph::{Level, Reason, Var};
use crate::escape::ops::{AllocationKind, Op};
use crate::model::Node;

use super::Lower;

impl<'p> Lower<'_, 'p> {
    /// The string that `template`, which is `expr`, makes; none when it has no values.
    pub(super) fn template(&mut self, expr: &'p Expr, template: &'p rtc_swc::ast::Tpl) -> Option<Var> {
        let texts = self.converted(&template.exprs);
        let made = (!texts.is_empty()).then(|| self.site(self.node(expr), AllocationKind::String));
        // A template with nothing else gives the text of its only value, which may be a string made before.
        let is_alone = template.quasis.iter().all(|part| part.raw.is_empty());
        if let (Some(made), [Some(text)], true) = (made, texts.as_slice(), is_alone) {
            self.push(Op::Flow(*text, made));
        }
        made
    }

    pub(super) fn object(&mut self, object: &'p ObjectLit) -> Var {
        let made = self.site(self.node(object), AllocationKind::Object);
        for prop in &object.props {
            let value = match prop {
                PropOrSpread::Spread(spread) => {
                    let value = self.expr(&spread.expr);
                    value.map(|v| self.own_values(v))
                }
                PropOrSpread::Prop(prop) => match prop.as_ref() {
                    Prop::Shorthand(name) => self.name(name),
                    Prop::KeyValue(kv) => self.expr(&kv.value),
                    Prop::Assign(assign) => self.expr(&assign.value),
                    Prop::Method(m) => self.function(self.node(m.function.as_ref())),
                    Prop::Getter(g) => self.accessor(self.node(g.function.as_ref()), made),
                    Prop::Setter(s) => self.accessor(self.node(s.function.as_ref()), made),
                },
            };
            self.push_store(value, made);
        }
        if self.model.gives_then(self.file, object) {
            // A microtask may call its `then`.
            self.push(Op::Raise(made, Level::Core, Reason::Native, true));
        }
        made
    }

    /// The function of an accessor of the literal `made`, which it holds when its code uses `this`.
    fn accessor(&mut self, node: Node, made: Var) -> Option<Var> {
        let function = self.function(node)?;
        if self.model.function_at(node).is_some_and(|id| self.facts.captures_object(id)) {
            self.push(Op::Hold(made, function));
        }
        Some(function)
    }

    /// The texts of values, whose `toString` may be a method of the program; none for one that holds no memory.
    fn converted(&mut self, exprs: &'p [Box<Expr>]) -> Vec<Option<Var>> {
        let mut texts = Vec::new();
        for expr in exprs {
            let ty = self.type_of(expr);
            let value = self.expr(expr);
            texts.push(value.map(|value| self.convert(value, ty)));
        }
        texts
    }

    /// Whether `expr` may give a `bigint`.
    pub(super) fn may_be_big(&self, expr: &Expr) -> bool {
        let types = &self.model.program.types;
        let is_big = |member: &TypeId| matches!(types.get(*member), Type::BigInt | Type::BigIntLiteral(_));
        self.type_of(expr).is_some_and(|ty| types.members(ty).iter().any(is_big))
    }

    pub(super) fn binary(&mut self, expr: &'p Expr, binary: &'p rtc_swc::ast::BinExpr) -> Option<Var> {
        let parts = [self.expr(&binary.left), self.expr(&binary.right)];
        if matches!(binary.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) {
            return self.either(parts);
        }
        let ty = self.type_of(expr);
        if ty == Some(well_known::BIGINT) {
            return Some(self.site(self.node(expr), AllocationKind::Native));
        }
        let is_text = binary.op == BinaryOp::Add && self.is_reference(ty);
        // An order takes the primitive of each side.
        if !is_text && !matches!(binary.op, BinaryOp::Lt | BinaryOp::LtEq | BinaryOp::Gt | BinaryOp::GtEq) {
            return None;
        }
        for (part, side) in parts.into_iter().zip([&binary.left, &binary.right]) {
            if let Some(part) = part {
                self.convert(part, self.type_of(side));
            }
        }
        is_text.then(|| self.site(self.node(expr), AllocationKind::String))
    }

    pub(super) fn assignment(&mut self, expr: &'p Expr, assign: &'p rtc_swc::ast::AssignExpr) -> Option<Var> {
        let (AssignTarget::Simple(simple), false) = (&assign.left, assign.op == AssignOp::Assign) else {
            let value = self.expr(&assign.right);
            self.assign(&assign.left, value, &assign.right);
            return value;
        };
        let target = self.target(simple);
        let old = target.as_ref().and_then(|target| self.read(target));
        let right = self.expr(&assign.right);
        let (written, given) =
            if matches!(assign.op, AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign) {
                // The value that was there stays, and it is the one of the expression.
                let old = old.map(|old| self.bare(old, expr));
                (right, self.either([old, right]))
            } else {
                let made =
                    self.computed_from(expr, [(old, self.target_type(simple)), (right, self.type_of(&assign.right))]);
                (made, made)
            };
        if let Some(target) = &target {
            self.write(target, written);
        }
        given
    }

    /// The value that an operator makes of `parts` for the assignment `expr`: a text or a `bigint`, or a number, which
    /// has no node.
    fn computed_from(&mut self, expr: &'p Expr, parts: [(Option<Var>, Option<TypeId>); 2]) -> Option<Var> {
        let ty = self.type_of(expr);
        if !self.is_reference(ty) {
            return None;
        }
        if ty == Some(well_known::BIGINT) {
            return Some(self.site(self.node(expr), AllocationKind::Native));
        }
        for (part, ty) in parts {
            if let Some(part) = part {
                self.convert(part, ty);
            }
        }
        Some(self.site(self.node(expr), AllocationKind::String))
    }

    /// The type of what `target` names.
    fn target_type(&self, target: &SimpleAssignTarget) -> Option<TypeId> {
        match target {
            SimpleAssignTarget::Ident(name) => self.type_of(&Expr::Ident(name.id.clone())),
            SimpleAssignTarget::Member(member) => self.type_of(&Expr::Member(member.clone())),
            SimpleAssignTarget::SuperProp(property) => self.type_of(&Expr::SuperProp(property.clone())),
            SimpleAssignTarget::Paren(e) => self.type_of(&e.expr),
            SimpleAssignTarget::TsNonNull(e) => self.type_of(&e.expr),
            _ => None,
        }
    }

    pub(super) fn element(&mut self, element: &'p JSXElement) -> Var {
        let made = self.site(self.node(element), AllocationKind::Element);
        for attr in &element.opening.attrs {
            let value = match attr {
                JSXAttrOrSpread::SpreadElement(spread) => {
                    let value = self.expr(&spread.expr);
                    value.map(|v| self.own_values(v))
                }
                JSXAttrOrSpread::JSXAttr(attr) => match &attr.value {
                    Some(JSXAttrValue::JSXExprContainer(container)) => self.jsx_expr(&container.expr),
                    Some(JSXAttrValue::JSXElement(element)) => Some(self.element(element)),
                    Some(JSXAttrValue::JSXFragment(fragment)) => {
                        self.children(&fragment.children, made);
                        None
                    }
                    Some(JSXAttrValue::Str(_)) | None => None,
                },
            };
            self.push_store(value, made);
        }
        self.children(&element.children, made);
        self.component(&element.opening.name, made);
        made
    }

    fn jsx_expr(&mut self, expr: &'p JSXExpr) -> Option<Var> {
        match expr {
            JSXExpr::Expr(expr) => self.expr(expr),
            JSXExpr::JSXEmptyExpr(_) => None,
        }
    }

    pub(super) fn children(&mut self, children: &'p [JSXElementChild], made: Var) {
        for child in children {
            let value = match child {
                JSXElementChild::JSXText(_) => None,
                JSXElementChild::JSXExprContainer(container) => self.jsx_expr(&container.expr),
                JSXElementChild::JSXSpreadChild(spread) => {
                    let value = self.expr(&spread.expr);
                    value.map(|v| self.load(v))
                }
                JSXElementChild::JSXElement(element) => Some(self.element(element)),
                JSXElementChild::JSXFragment(fragment) => {
                    self.children(&fragment.children, made);
                    None
                }
            };
            self.push_store(value, made);
        }
    }
}
