//! Calls: of a declared function, of a closure and of a member, with rest parameters and spread arguments.

use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::{CallExpr, Callee, Expr, ExprOrSpread, MemberExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Type as Checked, TypeId, well_known};

use crate::assign::{Reference, written_name};
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;

/// The arguments a call writes.
pub(crate) struct Arguments<'s> {
    pub args: &'s [ExprOrSpread],
    pub span: Span,
}

impl FunctionCx<'_, '_> {
    pub fn call(&mut self, expr: &Expr, call: &CallExpr) -> Lower<Value> {
        let Callee::Expr(callee) = &call.callee else { return self.fail(call.span, "this kind of call") };
        let arguments = Arguments { args: &call.args, span: call.span };
        let callee = bare(callee);
        let value = if let Some(symbol) = self.cx.named(callee).filter(|s| self.cx.is_function(*s)) {
            let (function, signature) = self.function_named(symbol, callee.span())?;
            let ty = self.cx.program().symbols[symbol].ty;
            let args = self.args(&arguments, ty, &signature)?;
            self.call_op(Op::Call { function, args }, signature.ret)
        } else if let (Expr::Member(member), None) = (callee, self.cx.named(callee)) {
            let object = self.expr(&member.obj)?;
            self.call_member(member, object, callee, &arguments, |_, callee| Ok(callee))?
        } else {
            let closure = self.expr(callee)?;
            self.call_value(closure, callee, &arguments)?
        };
        if self.checked(expr)? == well_known::NEVER {
            return Ok(self.never(Type::Undefined));
        }
        Ok(value)
    }

    /// The call of the member of `object` that `callee` names; `ready` checks a function kept in a field before the
    /// arguments are evaluated.
    pub fn call_member(
        &mut self,
        member: &MemberExpr,
        object: Value,
        callee: &Expr,
        arguments: &Arguments<'_>,
        ready: impl FnOnce(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<Value> {
        let name = written_name(&member.prop);
        if let (Type::Array(element), Some(name)) = (self.ty(object), &name)
            && name.parse::<f64>().is_err()
        {
            return self.array_method(object, &element, name, arguments);
        }
        let reference = self.member_reference(member, object)?;
        if let Reference::Property { receivers, name, .. } = &reference
            && self.cx.is_method(receivers, name)
        {
            return self.fail(callee.span(), "a call of a method");
        }
        let value = self.load(&reference, member.span)?;
        let value = ready(self, value)?;
        let value = self.present(value, member.span)?;
        self.call_value(value, callee, arguments)
    }

    /// The call of `closure`, the value of `callee`.
    pub fn call_value(&mut self, closure: Value, callee: &Expr, arguments: &Arguments<'_>) -> Lower<Value> {
        let Type::Closure(signature) = self.ty(closure) else {
            return self.fail(callee.span(), "a call of this value");
        };
        let ty = self.checked(callee)?;
        let args = self.args(arguments, ty, &signature)?;
        Ok(self.call_op(Op::CallIndirect { closure, args }, signature.ret.clone()))
    }

    fn array_method(&mut self, array: Value, element: &Type, name: &str, arguments: &Arguments<'_>) -> Lower<Value> {
        if name != "push" {
            return self.fail(arguments.span, format!("the method `{name}` of an array"));
        }
        let mut values = Vec::new();
        for arg in arguments.args {
            values.push((self.expr(&arg.expr)?, arg.spread.is_some()));
        }
        for (value, spread) in values {
            if spread {
                self.append(array, value, 0, arguments.span)?;
            } else {
                let value = self.fitted(value, element, arguments.span)?;
                self.push(array, value);
            }
        }
        let length = self.length(array);
        Ok(self.as_number(length))
    }

    /// Whether the function whose checker's type is `ty` ends in a rest parameter.
    fn has_rest(&self, ty: TypeId) -> bool {
        let types = self.cx.types();
        types.members(ty).into_iter().any(|member| match types.get(member) {
            Checked::Object { calls, .. } => calls.iter().any(|c| c.params.last().is_some_and(|p| p.rest)),
            _ => false,
        })
    }

    /// The arguments of a call of a function of the checker's type `ty`, each as its parameter takes it, with
    /// `undefined` for the ones left out and an array for a rest parameter.
    fn args(&mut self, arguments: &Arguments<'_>, ty: TypeId, signature: &Signature) -> Lower<Vec<Value>> {
        let span = arguments.span;
        let plain = signature.params.len() - usize::from(self.has_rest(ty));
        let (own, rest) = arguments.args.split_at(plain.min(arguments.args.len()));
        let mut values = Vec::new();
        for arg in own {
            if arg.spread.is_some() {
                return self.fail(arg.expr.span(), "a spread argument for a parameter that is not a rest");
            }
            values.push(self.expr(&arg.expr)?);
        }
        while values.len() < plain {
            values.push(self.undefined());
        }
        let mut out = Vec::new();
        for (value, ty) in values.into_iter().zip(&signature.params) {
            out.push(self.convert(value, ty, span)?);
        }
        if let Some(Type::Array(element)) = signature.params.get(plain) {
            let capacity = self.int(Type::I64, i64::from(crate::ssa::index(rest.len())));
            let array = self.new_array(element, capacity);
            for arg in rest {
                let value = self.expr(&arg.expr)?;
                if arg.spread.is_some() {
                    self.append(array, value, 0, arg.expr.span())?;
                } else {
                    let value = self.fitted(value, element, arg.expr.span())?;
                    self.push(array, value);
                }
            }
            out.push(array);
        }
        Ok(out)
    }
}
