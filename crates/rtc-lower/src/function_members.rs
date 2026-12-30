//! `call`, `apply` and `bind` of a function (019 FR-007). A function that declares the type of `this` takes the receiver
//! as its first parameter (see [`crate::receivers`]). Of the others, only a method read as a value uses it: it goes in
//! the environment of its closure, which has none.

use rtc_analysis::escape::Region;
use rtc_analysis::model::{ClassId, FunctionId, FunctionKind, Node, Param};
use rtc_ir::{Field, Op, Signature, Type, Value};
use rtc_swc::ast::{Expr, ExprOrSpread, MemberExpr, Pat};
use rtc_swc::common::{Span, Spanned};

use crate::assign::written_name;
use crate::calls::Arguments;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;
use crate::new_target::is_new_target;

/// The methods every function has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Call,
    Apply,
    Bind,
}

impl Method {
    /// The one `member` names.
    pub fn of(member: &MemberExpr) -> Option<Self> {
        match written_name(&member.prop)?.as_str() {
            "call" => Some(Self::Call),
            "apply" => Some(Self::Apply),
            "bind" => Some(Self::Bind),
            _ => None,
        }
    }

    /// The arguments for the function among `written`, those after the receiver: `apply` spreads its list.
    fn arguments(self, written: &[ExprOrSpread]) -> Vec<ExprOrSpread> {
        let listed = |arg: &ExprOrSpread| ExprOrSpread { spread: Some(arg.expr.span()), ..arg.clone() };
        if self == Self::Apply { written.iter().map(listed).collect() } else { written.to_vec() }
    }
}

impl FunctionCx<'_, '_> {
    /// `C.f.call(D, …)`, `C.f.apply(D, …)` or `C.f.bind(D, …)`, with `f` a static method and `C` and `D` classes; none
    /// for any other call.
    pub fn call_on_class(&mut self, member: &MemberExpr, arguments: &Arguments<'_>) -> Lower<Option<Value>> {
        let (Some(method), Expr::Member(function), Some((receiver, rest))) =
            (Method::of(member), bare(&member.obj), arguments.args.split_first())
        else {
            return Ok(None);
        };
        let Some(name) = written_name(&function.prop) else { return Ok(None) };
        let Some(owner) = self.class_value(&function.obj)? else { return Ok(None) };
        let Some(of) = self.class_value(&receiver.expr)? else { return Ok(None) };
        let static_owner = self.cx.static_owner(owner.class, Member::method(&name));
        let inherits = static_owner.is_some_and(|c| self.cx.shared.model.ancestry(of.class).contains(&c));
        if !inherits && static_owner.is_some_and(|c| self.cx.uses_static_this(c, Member::method(&name))) {
            return self.fail(receiver.expr.span(), "a class without this static method as its receiver");
        }
        let rest = Arguments { args: &method.arguments(rest), span: arguments.span, by_native: true, texts: None };
        if method != Method::Bind {
            return self.call_static(of, owner.class, Member::method(&name), &rest);
        }
        let closure = self.static_method_value((of, owner.class), &name, true, function.span)?;
        self.bound((closure, None), &member.obj, &rest).map(Some)
    }

    /// The call of one of the methods every function has on `closure`, the value of the object of `member`; none for
    /// any other member.
    pub fn function_method(
        &mut self,
        member: &MemberExpr,
        closure: Value,
        arguments: &Arguments<'_>,
    ) -> Lower<Option<Value>> {
        let (Some(method), Some((receiver, rest))) = (Method::of(member), arguments.args.split_first()) else {
            return Ok(None);
        };
        let given = self.expr(&receiver.expr)?;
        let Type::Closure(signature) = self.ty(closure) else { return Ok(None) };
        let closure = if signature.receiver { closure } else { self.with_receiver(closure, given)? };
        let rest = Arguments { args: &method.arguments(rest), span: arguments.span, by_native: true, texts: None };
        if method == Method::Bind {
            return self.bound((closure, Some(given)), &member.obj, &rest).map(Some);
        }
        self.call_value_on(Some(given), closure, &member.obj, &rest).map(Some)
    }

    /// The `name` or the `length` of a function, which its declaration tells; none for any other member. The function has
    /// to be named where it is read: a value of a function type does not say which one it holds.
    pub fn function_constant(&mut self, member: &MemberExpr) -> Lower<Option<Value>> {
        let Some(asked) = written_name(&member.prop).filter(|name| matches!(name.as_str(), "name" | "length")) else {
            return Ok(None);
        };
        let object = bare(&member.obj);
        if is_new_target(object) {
            return self.new_target_constant(&asked, member.span).map(Some);
        }
        let functions = if let Some(class) = self.class_value(object)? {
            if self.cx.has_static(class.class, &asked) {
                return Ok(None);
            }
            let info = self.cx.shared.model.classes[class.class].as_ref();
            info.map(|info| (info.name.clone(), info.constructor)).into_iter().collect()
        } else {
            let ty = self.checked(object)?;
            if !self.cx.is_callable(ty) {
                return Ok(None);
            }
            self.functions_named(object)?
        };
        let model = self.cx.shared.model;
        let known = |(name, id): &(String, FunctionId)| (name.clone(), arity(&model.functions[*id].params));
        let mut known: Vec<(String, u32)> = functions.iter().map(known).collect();
        known.dedup_by(|a, b| if asked == "name" { a.0 == b.0 } else { a.1 == b.1 });
        let [(name, length)] = known.as_slice() else {
            return self.fail(member.span, format!("the `{asked}` of a function that is not named here"));
        };
        Ok(Some(if asked == "name" { self.string(name) } else { self.number(f64::from(*length)) }))
    }

    /// The functions that `expr` may name, with their names: a declared one, the one a constant holds, or the methods of
    /// the classes of an object.
    fn functions_named(&mut self, expr: &Expr) -> Lower<Vec<(String, FunctionId)>> {
        let model = self.cx.shared.model;
        if let Some(symbol) = self.cx.named(expr) {
            let id = model.function_of(symbol);
            return Ok(id.map(|id| (model.functions[id].name.clone(), id)).into_iter().collect());
        }
        let Expr::Member(member) = expr else {
            let node = Node::new(self.cx.file, expr.span());
            let id = model.functions.iter().position(|function| function.node == node);
            return Ok(id.map(|id| (String::new(), id)).into_iter().collect());
        };
        let Some(name) = written_name(&member.prop) else { return Ok(Vec::new()) };
        let (classes, is_static) = if let Some(class) = self.class_value(&member.obj)? {
            (vec![class.class], true)
        } else {
            let object = self.receiver(&member.obj)?;
            let receivers = [self.checked(&member.obj)?];
            let holders = self.holders(object, &receivers, Member::method(&name));
            (holders.classes.iter().map(|key| self.cx.instance(*key).class).collect(), false)
        };
        let of = |class: ClassId| model.method(class, &name, FunctionKind::Method, is_static)?.function;
        Ok(classes.into_iter().filter_map(of).map(|id| (name.clone(), id)).collect())
    }

    /// `closure` with `receiver` as its environment, if it is an object and the closure has none.
    pub fn with_receiver(&mut self, closure: Value, receiver: Value) -> Lower<Value> {
        let ty = self.ty(receiver);
        let result = self.ty(closure);
        if let Type::Union(_) = ty {
            return self.per_member(receiver, &result, |f, inner, _| f.with_receiver(closure, inner).map(Some));
        }
        if !ty.is_object() {
            return Ok(closure);
        }
        let object = self.cast(receiver, &Type::Ptr);
        Ok(self.body.emit(Op::BindClosure { closure, object }, result))
    }

    /// A new array with the elements of `first` and then those of `second`.
    fn concatenated(&mut self, first: Value, second: Value, span: Span) -> Lower<Value> {
        let Type::Array(element) = self.ty(first) else { return self.fail(span, "a list that is not an array") };
        let capacity = self.length(first);
        let out = self.new_array(&element, capacity, Region::Heap);
        for list in [first, second] {
            self.each_index(list, 0, |f, at, _, _| {
                let value = f.element(list, at, &element);
                f.push(out, value);
                Ok(())
            })?;
        }
        Ok(out)
    }

    /// The closure that calls `closure`, the value of `function`, with `arguments` before its own. The analysis takes
    /// `bind` for a native function that keeps what it gets, so all of it is on the heap.
    fn bound(
        &mut self,
        (closure, this): (Value, Option<Value>),
        function: &Expr,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let span = arguments.span;
        let Type::Closure(whole) = self.ty(closure) else { return self.fail(span, "`bind` of this value") };
        if arguments.args.is_empty() && !whole.receiver {
            return Ok(closure);
        }
        let signature = whole.without_receiver();
        let ty = self.checked(function)?;
        let rest = self.cx.has_rest(ty);
        let count = arguments.args.len().min(signature.params.len() - usize::from(rest));
        let (given, more) = arguments.args.split_at(count);
        // The values for a rest parameter go in an array of their own, before those of each call.
        let more = Arguments { args: more, span, by_native: true, texts: None };
        let kept = !more.args.is_empty();
        let mut values = vec![closure];
        values.extend(self.after_receiver(this, &whole, Vec::new(), span)?);
        values.extend(self.args(
            &Arguments { args: given, span, by_native: true, texts: None },
            false,
            &signature.params[..count],
        )?);
        if kept {
            values.extend(self.args(&more, true, &signature.params[count..])?);
        }
        let types: Vec<Type> = values.iter().map(|value| self.ty(*value)).collect();
        let field = |(at, ty): (usize, &Type)| Field { name: at.to_string(), ty: ty.clone(), optional: false };
        let shape = self.cx.shape("bound", types.iter().enumerate().map(field).collect());
        let environment = self.alloc(shape, Region::Heap);
        for (at, value) in (0..).zip(values) {
            self.store_field(environment, at, value);
        }
        let left = Signature::new(signature.params[count..].to_vec(), signature.ret.clone()).with_rest(rest);
        let name = format!("@bound{}", self.cx.made.len());
        self.closure_of(name, (left, Some(environment)), span, |f, params| {
            let Some(environment) = f.env else { return f.fail(span, "`bind` without an environment") };
            let held = (0..).zip(&types).map(|(at, ty)| f.load_field(environment, at, ty.clone()));
            let mut args: Vec<Value> = held.collect();
            let closure = args.remove(0);
            let first = if kept { args.pop() } else { None };
            match (first, params) {
                (Some(first), [last]) => args.push(f.concatenated(first, *last, span)?),
                _ => args.extend(params),
            }
            let value = f.call_op(Op::CallIndirect { closure, args }, signature.ret.clone());
            f.return_value(value, span)
        })
    }
}

/// The `length` of a function: its parameters before the first with a default and the rest one.
pub(crate) fn arity(params: &[Param<'_>]) -> u32 {
    let is_plain = |param: &&Param<'_>| match param {
        Param::Pattern(pat) => !matches!(pat, Pat::Assign(_) | Pat::Rest(_)),
        Param::Field(_) => true,
        Param::FieldDefault(_) => false,
    };
    crate::ssa::index(params.iter().take_while(is_plain).count())
}
