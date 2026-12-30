//! `value instanceof Class` (007 FR-003): what its operands may be, and the `[Symbol.hasInstance]` method that decides it
//! when `Class` has one. The linked program calls that method.

use rtc_swc::ast::{
    BinExpr, BinaryOp, CallExpr, Callee, ComputedPropName, Expr, ExprOrSpread, Ident, IdentName, MemberExpr,
    MemberProp, PrivateName,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::flow::Fact;
use crate::intern::{Access, PredicateTarget, Property, Signature, Type, TypeId, well_known};
use crate::ir::Program;

/// The method that says whether a value is an instance of the object that has it.
const HAS_INSTANCE: &str = "[Symbol.hasInstance]";

impl Checker {
    /// What `#name in operand` tells: the operand is an object of the class around that declares the name, or it is not.
    pub(crate) fn private_test(&mut self, name: &PrivateName, operand: &Expr, truthy: bool) -> Option<Fact> {
        let name = format!("#{}", name.name);
        let (symbol, ty) = self.reference(operand)?;
        let around: Vec<u32> = self.class_stack.iter().rev().copied().collect();
        let (class, is_static) = around.into_iter().find_map(|class| {
            let is_own = |p: &Property| p.name == name && p.access == Access::Private(class);
            let info = &self.classes[class as usize];
            let is_static = info.statics.iter().any(is_own);
            let is_of_objects = self.types.declared_properties(info.instance).iter().any(is_own);
            (is_static || is_of_objects).then_some((class, is_static))
        })?;
        let info = &self.classes[class as usize];
        let asked = if is_static { info.value } else { info.instance };
        let kept = if truthy { self.narrowed_to(ty, asked, true) } else { self.narrowed_from(ty, asked, true) };
        Some((symbol, kept))
    }

    /// The operands of the `instanceof` of `binary`: TS2358 for a primitive on the left, which is no object, TS2359 for
    /// one on the right, which has no instances, and TS2860 and TS2861 for what `[Symbol.hasInstance]` cannot take or
    /// give.
    pub(crate) fn check_instance_test(&mut self, binary: &BinExpr, left: TypeId, right: TypeId) {
        if self.is_primitive(left) {
            let message = "The left-hand side of an 'instanceof' expression must be of type 'any', an object type or a type parameter.";
            self.report_official(2358, binary.left.span(), message.to_owned());
        }
        if self.is_primitive(right) {
            let message = "The right-hand side of an 'instanceof' expression must be either of type 'any', a class, function, or other type assignable to the 'Function' interface type, or an object type with a 'Symbol.hasInstance' method.";
            self.report_official(2359, binary.right.span(), message.to_owned());
            return;
        }
        let Some(signature) = self.instance_signature(right) else { return };
        if !self.is_primitive(left) && signature.params.first().is_some_and(|param| !self.assignable(left, param.ty)) {
            let message = "The left-hand side of an 'instanceof' expression must be assignable to the first argument of the right-hand side's '[Symbol.hasInstance]' method.";
            self.report_official(2860, binary.left.span(), message.to_owned());
        }
        if !self.assignable(signature.ret, well_known::BOOLEAN) {
            let message = "An object's '[Symbol.hasInstance]' method must return a boolean value for it to be used on the right-hand side of an 'instanceof' expression.";
            self.report_official(2861, binary.right.span(), message.to_owned());
        }
    }

    /// The signature of the `[Symbol.hasInstance]` of a value of type `right`.
    fn instance_signature(&mut self, right: TypeId) -> Option<Signature> {
        let right = self.types.expand(right);
        let method = match self.types.get(right) {
            Type::Class(id) => self.classes[*id as usize].statics.iter().find(|p| p.name == HAS_INSTANCE)?.ty,
            _ => self.own_property(right, HAS_INSTANCE)?,
        };
        let Type::Object { calls, .. } = self.types.get(method) else { return None };
        calls.first().cloned()
    }

    /// What the predicate of the `[Symbol.hasInstance]` of `class` tells of `operand`; none when it has no predicate.
    pub(crate) fn instance_facts(&mut self, operand: &Expr, class: &Expr, truthy: bool) -> Option<Vec<Fact>> {
        let right = self.ir.type_of(self.file, class)?;
        let predicate = self.instance_signature(right)?.predicate?;
        if predicate.asserts || !matches!(predicate.target, PredicateTarget::Param(0)) {
            return None;
        }
        Some(self.facts_of_predicate(operand, predicate.ty?, truthy))
    }
}

/// Makes `expr` a call of the `[Symbol.hasInstance]` of its right side when it is an `instanceof` of a value with one.
pub(crate) fn call_has_instance(program: &mut Program, file: usize, expr: &mut Expr) {
    let Expr::Bin(binary) = expr else { return };
    if binary.op != BinaryOp::InstanceOf {
        return;
    }
    let Some(method) = program.type_of(file, &binary.right).and_then(|right| method_of(program, right)) else { return };
    let span = binary.span;
    let callee = Expr::Member(MemberExpr { span, obj: binary.right.clone(), prop: has_instance(span) });
    program.set_type(file, &callee, method);
    let args = vec![ExprOrSpread { spread: None, expr: binary.left.clone() }];
    let callee = Callee::Expr(Box::new(callee));
    *expr = Expr::Call(CallExpr { span, callee, args, ..CallExpr::default() });
    program.set_type(file, expr, well_known::BOOLEAN);
}

/// The type of the `[Symbol.hasInstance]` of a value of type `ty`.
fn method_of(program: &mut Program, ty: TypeId) -> Option<TypeId> {
    let ty = program.types.expand(ty);
    let properties = match program.types.get(ty) {
        Type::Class(_) => program.classes.iter().find(|class| class.value == ty)?.statics.clone(),
        _ => program.types.object_properties(ty)?,
    };
    properties.into_iter().find(|property| property.name == HAS_INSTANCE).map(|property| property.ty)
}

/// The key `[Symbol.hasInstance]`.
fn has_instance(span: Span) -> MemberProp {
    let symbol = Expr::Ident(Ident::from(("Symbol".into(), span)));
    let name = IdentName { span, sym: "hasInstance".into() };
    let key = Expr::Member(MemberExpr { span, obj: Box::new(symbol), prop: MemberProp::Ident(name) });
    MemberProp::Computed(ComputedPropName { span, expr: Box::new(key) })
}
