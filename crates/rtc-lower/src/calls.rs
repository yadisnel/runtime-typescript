//! Calls: of a declared function, of a closure and of a member, with rest parameters and spread arguments.

use rtc_ir::inst::{ConvertOp, IntCond};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{CallExpr, Callee, Expr, ExprOrSpread, MemberExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::well_known;
use rtc_types::ir::SymbolId;

use crate::assign::{Reference, written_name};
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;
use crate::math::OPERATIONS;
use crate::runtime::{self, REGION_HEAP};

/// The arguments a call writes.
pub(crate) struct Arguments<'s> {
    pub args: &'s [ExprOrSpread],
    pub span: Span,
}

impl FunctionCx<'_, '_> {
    pub fn call(&mut self, expr: &Expr, call: &CallExpr) -> Lower<Value> {
        let arguments = Arguments { args: &call.args, span: call.span };
        let callee = match &call.callee {
            Callee::Expr(callee) => callee,
            Callee::Super(_) => return self.super_constructor(&arguments),
            Callee::Import(_) => return self.fail(call.span, "this kind of call"),
        };
        let callee = bare(callee);
        if let Some(class) = self.class_value(callee)? {
            return self.object_of(class, &arguments);
        }
        let value = if let Some(symbol) = self.cx.named(callee).filter(|s| self.cx.is_function(*s)) {
            self.call_declared(symbol, None, callee, &arguments)?
        } else if let Some(name) = self.cx.runtime_name(callee) {
            self.call_of_runtime(&name, &arguments)?
        } else if let Expr::SuperProp(prop) = callee {
            self.call_super(prop, &arguments)?
        } else if let (Expr::Member(member), None) = (callee, self.cx.named(callee)) {
            self.call_of_member(member, callee, &arguments)?
        } else {
            let closure = self.expr(callee)?;
            self.call_value(closure, callee, &arguments)?
        };
        if self.checked(expr)? == well_known::NEVER {
            return Ok(self.never(Type::Undefined));
        }
        Ok(value)
    }

    /// The call of the declared function `symbol` that `callee` names; `first` is the value of an argument before those
    /// of `arguments`.
    pub fn call_declared(
        &mut self,
        symbol: SymbolId,
        first: Option<Value>,
        callee: &Expr,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let given = self.cx.given(arguments.span);
        let (function, ty) = self.function_named(symbol, &given, callee.span())?;
        let signature = self.cx.signature_of(ty, callee.span())?;
        let args = self.args_after(first, arguments, self.cx.has_rest(ty), &signature.params)?;
        Ok(self.call_op(Op::Call { function, args }, signature.ret))
    }

    /// The call of `name`, a function that a module of the toolchain declares without a body.
    fn call_of_runtime(&mut self, name: &str, arguments: &Arguments<'_>) -> Lower<Value> {
        if let Some(value) = self.call_of_core(name, arguments)? {
            return Ok(value);
        }
        if name != "captureStack" {
            return self.fail(arguments.span, "the stack of an error");
        }
        let args = self.args(arguments, false, &[Type::Ptr])?;
        Ok(self.call_runtime("rt_error_capture", args))
    }

    /// The call of a function of `std/lang/native.ts` that is an operation of the IR; none for any other.
    fn call_of_core(&mut self, name: &str, arguments: &Arguments<'_>) -> Lower<Option<Value>> {
        let args = arguments.args.iter().map(|arg| &*arg.expr).collect::<Vec<_>>();
        let value = match (name, args.as_slice()) {
            ("integer", [value]) => {
                let value = self.expr(value)?;
                let whole = self.whole(value);
                self.as_number(whole)
            }
            ("elementAt", [array, at]) => {
                let array = self.expr(array)?;
                let at = self.expr(at)?;
                let Type::Array(element) = self.ty(array) else {
                    return self.fail(arguments.span, "an element of a value that is not an array");
                };
                let at = self.whole(at);
                self.element(array, at, &element)
            }
            ("retyped", [value]) => {
                let value = self.expr(value)?;
                let target = self.cx.given(arguments.span).get(1).copied();
                let target = target.map(|ty| self.cx.value_type(ty, arguments.span)).transpose()?;
                self.convert(value, &target.unwrap_or_else(|| self.ty(value)), arguments.span)?
            }
            ("textOf", [value]) => {
                let types = self.cx.given(arguments.span);
                let value = self.expr(value)?;
                self.text_of(value, &types, arguments.span)?
            }
            ("keysOf" | "valuesOf" | "isArrayValue" | "isList" | "setFrozen" | "isFrozenValue", [value]) => {
                self.about_properties(name, value, arguments.span)?
            }
            ("toNumber", [value]) => {
                let value = self.expr(value)?;
                self.number_of(value, arguments.span)?
            }
            ("flatInto", [target, value, depth]) => {
                let target = self.expr(target)?;
                let value = self.expr(value)?;
                let depth = self.expr(depth)?;
                let depth = self.whole(depth);
                self.flat_into(target, value, depth, arguments.span)?;
                self.undefined()
            }
            _ if OPERATIONS.contains(&name) => self.operation(name, &args, arguments.span)?,
            _ => return self.native_function(name, &args),
        };
        Ok(Some(value))
    }

    /// The call of a runtime function: its numbers are the whole part of what it is given, and its last argument is
    /// the region of what it makes.
    fn native_function(&mut self, name: &str, args: &[&Expr]) -> Lower<Option<Value>> {
        let Some((function, params)) = runtime::native(name) else { return Ok(None) };
        let mut values = Vec::new();
        for (arg, param) in args.iter().zip(params) {
            let value = self.expr(arg)?;
            values.push(match (self.ty(value), param) {
                (Type::F64, Type::I64 | Type::I32) => {
                    self.body.emit(Op::Convert { op: ConvertOp::Ftosi, ty: param.clone(), arg: value }, param.clone())
                }
                (Type::I1, Type::I8) => {
                    self.body.emit(Op::Convert { op: ConvertOp::Uext, ty: Type::I8, arg: value }, Type::I8)
                }
                (Type::Array(_), Type::Ptr) => {
                    self.body.emit(Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: value }, Type::Ptr)
                }
                (ty, param) if ty == *param => value,
                (ty, _) => return self.fail(arg.span(), format!("a value of type {ty} for the runtime")),
            });
        }
        if values.len() < params.len() {
            values.push(self.int(Type::I8, REGION_HEAP));
        }
        let given = self.call_runtime(function, values);
        let value = match self.ty(given) {
            Type::I64 | Type::I32 => self.as_number(given),
            Type::I8 => {
                let zero = self.int(Type::I8, 0);
                self.compare(IntCond::Ne, given, zero)
            }
            // An array, whose type only the program knows.
            Type::Ptr => {
                let ty = Type::array(Type::Str);
                self.body.emit(Op::Convert { op: ConvertOp::Cast, ty: ty.clone(), arg: given }, ty)
            }
            _ => given,
        };
        Ok(Some(value))
    }

    /// The call of `member`, a static method of a class or a member of a value.
    fn call_of_member(&mut self, member: &MemberExpr, callee: &Expr, arguments: &Arguments<'_>) -> Lower<Value> {
        if let Some(value) = self.call_on_class(member, arguments)? {
            return Ok(value);
        }
        if let Some(class) = self.class_value(&member.obj)? {
            let Some(name) = written_name(&member.prop) else { return self.fail(member.span, "a computed member") };
            if let Some(value) = self.call_static(class, class.class, &name, arguments)? {
                return Ok(value);
            }
            let closure = self.read_static(class, &name, member.span)?;
            let closure = self.present(closure, member.span)?;
            return self.call_value(closure, callee, arguments);
        }
        let object = self.receiver(&member.obj)?;
        self.call_member(member, object, callee, arguments, |_, callee| Ok(callee))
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
        if let Type::Closure(_) = self.ty(object)
            && let Some(value) = self.function_method(member, object, arguments)?
        {
            return Ok(value);
        }
        let reference = self.member_reference(member, object)?;
        if let Reference::Property { receivers, name, .. } = &reference {
            let holders = self.holders(object, receivers, Member::method(name));
            if !holders.classes.is_empty() {
                return self.call_method((object, receivers, name), &holders, callee, arguments);
            }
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
        let args = self.args(arguments, self.cx.has_rest(ty), &signature.params)?;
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

    /// The arguments of a call of a function with the parameters `params`, each as its parameter takes it, with
    /// `undefined` for the ones left out and an array for the last one when it is a `rest`.
    pub fn args(&mut self, arguments: &Arguments<'_>, rest: bool, params: &[Type]) -> Lower<Vec<Value>> {
        self.args_after(None, arguments, rest, params)
    }

    /// The same, after `first`, the value of the first argument when the call has it already.
    fn args_after(
        &mut self,
        first: Option<Value>,
        arguments: &Arguments<'_>,
        rest: bool,
        params: &[Type],
    ) -> Lower<Vec<Value>> {
        let span = arguments.span;
        let plain = params.len() - usize::from(rest);
        let written: Vec<&ExprOrSpread> = arguments.args.iter().flat_map(spread_elements).collect();
        let mut values: Vec<Value> = first.into_iter().collect();
        let mut written = written.iter();
        while values.len() < plain
            && let Some(arg) = written.next()
        {
            let value = self.expr(&arg.expr)?;
            values.extend(if arg.spread.is_some() { self.positions(value, arg.expr.span())? } else { vec![value] });
        }
        let rest = written.as_slice();
        // The elements of a tuple that go in the array of the rest parameter.
        let over = values.split_off(plain.min(values.len()));
        while values.len() < plain {
            values.push(self.undefined());
        }
        let mut out = Vec::new();
        for (value, ty) in values.into_iter().zip(params) {
            out.push(self.convert(value, ty, span)?);
        }
        if let Some(Type::Array(element)) = params.get(plain) {
            out.push(self.rest_array(over, rest, element, span)?);
        }
        Ok(out)
    }

    /// The array of a rest parameter: `values`, and then those of `rest`.
    fn rest_array(&mut self, values: Vec<Value>, rest: &[&ExprOrSpread], element: &Type, span: Span) -> Lower<Value> {
        let capacity = self.int(Type::I64, i64::from(crate::ssa::index(values.len() + rest.len())));
        let array = self.new_array(element, capacity);
        self.push_all(array, values, element, span)?;
        for arg in rest {
            let value = self.expr(&arg.expr)?;
            let span = arg.expr.span();
            match self.ty(value) {
                Type::Struct(_) if arg.spread.is_some() => {
                    let values = self.positions(value, span)?;
                    self.push_all(array, values, element, span)?;
                }
                _ if arg.spread.is_some() => self.append(array, value, 0, span)?,
                _ => self.push_all(array, vec![value], element, span)?,
            }
        }
        Ok(array)
    }

    fn push_all(&mut self, array: Value, values: Vec<Value>, element: &Type, span: Span) -> Lower<()> {
        for value in values {
            let value = self.fitted(value, element, span)?;
            self.push(array, value);
        }
        Ok(())
    }

    /// The values of the positions of `tuple`, which an argument spreads.
    fn positions(&mut self, tuple: Value, span: Span) -> Lower<Vec<Value>> {
        let Type::Struct(shape) = self.ty(tuple) else {
            return self.fail(span, "a spread argument of any length for a parameter that is not a rest");
        };
        let types: Vec<Type> = self.cx.out.shapes[shape as usize].fields.iter().map(|f| f.ty.clone()).collect();
        Ok((0..).zip(types).map(|(at, ty)| self.load_field(tuple, at, ty)).collect())
    }
}

/// The arguments `arg` stands for: `...[a, b]` passes the elements one by one.
fn spread_elements(arg: &ExprOrSpread) -> Vec<&ExprOrSpread> {
    let elements = match bare(&arg.expr) {
        Expr::Array(array) if arg.spread.is_some() => array.elems.iter().map(Option::as_ref).collect(),
        _ => None,
    };
    let plain = elements.filter(|elements: &Vec<&ExprOrSpread>| elements.iter().all(|e| e.spread.is_none()));
    plain.unwrap_or_else(|| vec![arg])
}
