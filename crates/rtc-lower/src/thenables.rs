//! Objects of the program with a `then` where a promise is asked for (009 FR-019). `std/lang/promise.ts` makes a promise
//! that stands for the object, whose `then` it calls in a microtask. Here are the functions that say whether an object
//! has a `then` and call it, and the test of a value whose type leaves open whether it is a promise.

use rtc_analysis::layout::Field as Placed;
use rtc_analysis::model::FunctionKind;
use rtc_analysis::repr::Repr;
use rtc_analysis::shapes::ShapeId;
use rtc_ir::inst::IntCond;
use rtc_ir::{BlockId, Edge, Op, Signature, Type, Value};
use rtc_swc::common::Span;
use rtc_types::ir::SymbolId;

use crate::body::to;
use crate::casts::kind_name;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::instances::ClassKey;
use crate::shape_walk::property_name;
use crate::ssa::index;
use crate::types::any_closure;

/// The method that makes an object one to wait for.
const THEN: &str = "then";

/// What a value turned out to be.
#[derive(Clone, Copy)]
pub(crate) enum Settling {
    /// This promise, or an object it stands for.
    Promise(Value),
    /// A value that is no promise.
    Plain(Value),
}

/// What to do with each; it gives nothing when it leaves its block.
pub(crate) type Each<'e, 'm, 'a> = &'e mut dyn FnMut(&mut FunctionCx<'m, 'a>, Settling) -> Lower<Option<Value>>;

impl ModuleCx<'_> {
    /// The shapes of the objects with a `then` to call.
    fn thenables(&self) -> Vec<ShapeId> {
        if self.program().thenables.is_none() {
            return Vec::new();
        }
        let shapes = &self.shapes().shapes;
        let holds_function = |field: &Placed| field.repr.has_closure() || field.repr == Repr::Any;
        let has_field = |id: usize| {
            shapes[id].layout.fields.iter().any(|field| property_name(&field.name) == THEN && holds_function(field))
        };
        (0..shapes.len()).filter(|id| self.then_of(*id).is_some() || has_field(*id)).collect()
    }

    /// The method or the getter `then` of the objects of the shape `id`, with their class and the one that declares it.
    fn then_of(&self, id: ShapeId) -> Option<(ClassKey, ClassKey, Member<'static>)> {
        let key = self.shared.instances.of_shape(id)?;
        let members = [Member::method(THEN), Member::getter(THEN)];
        members.into_iter().find_map(|member| Some((key, self.owner(key, member)?, member)))
    }

    /// Whether a value of type `ty` may be an object with a `then`.
    fn may_have_then(&self, ty: &Type) -> bool {
        self.program().thenables.is_some() && matches!(ty, Type::Struct(_) | Type::Ptr) && !self.is_tuple(ty)
    }

    /// Whether a value of type `ty` may be a promise or an object with a `then`.
    pub fn may_be_promise(&self, ty: &Type) -> bool {
        let is_one = |ty: &Type| matches!(ty, Type::Promise(_) | Type::Ptr) || self.may_have_then(ty);
        self.members(ty).iter().any(|ty| match self.held(ty) {
            Some(held) => self.members(&held).iter().any(is_one),
            None => is_one(ty),
        })
    }

    /// Whether a value of type `member` may be an object that a promise of `target` stands for.
    pub fn adopts(&self, member: &Type, target: &Type) -> bool {
        self.may_have_then(member) && self.promise_in(target).is_some()
    }
}

impl<'m, 'a> FunctionCx<'m, 'a> {
    /// Gives to `each` the promise that `value` is, or the one that stands for it, or `value` itself; joins the
    /// results, of type `result`.
    pub fn per_promise(
        &mut self,
        value: Value,
        (result, span): (&Type, Span),
        each: Each<'_, 'm, 'a>,
    ) -> Lower<Option<Value>> {
        let ty = self.ty(value);
        if let Type::Promise(_) = ty {
            return each(self, Settling::Promise(value));
        }
        if !self.cx.may_be_promise(&ty) {
            return each(self, Settling::Plain(value));
        }
        let (join, out) = self.join(result.clone());
        let plain = self.body.block();
        self.promises_in(value, (plain, join, span), each)?;
        self.body.go_to(plain);
        let given = each(self, Settling::Plain(value))?;
        self.leave_with(join, given);
        self.body.go_to(join);
        Ok(Some(out))
    }

    /// Jumps to `join` with what a branch gave.
    fn leave_with(&mut self, join: BlockId, given: Option<Value>) {
        match given {
            Some(given) => self.body.jump_with(join, given),
            None => self.body.end(Op::Unreachable),
        }
    }

    /// Goes to `join` for the promises that `value` may be, and to `plain` for any other value.
    fn promises_in(
        &mut self,
        value: Value,
        (plain, join, span): (BlockId, BlockId, Span),
        each: Each<'_, 'm, 'a>,
    ) -> Lower<()> {
        let ty = self.ty(value);
        if let Type::Promise(_) = ty {
            let given = each(self, Settling::Promise(value))?;
            self.leave_with(join, given);
            return Ok(());
        }
        if !self.cx.may_be_promise(&ty) {
            self.body.jump(plain);
            return Ok(());
        }
        if let Type::Union(_) = ty {
            return self.promises_of_union(value, (plain, join, span), each);
        }
        if let Some(held) = self.cx.held(&ty) {
            let inner = self.load_field(value, 0, held);
            return self.promises_in(inner, (plain, join, span), each);
        }
        if self.cx.is_view(&ty) {
            let whole = self.seen_through(value);
            return self.promises_in(whole, (plain, join, span), each);
        }
        if ty == Type::Ptr {
            let shown = Type::promise(self.cx.unknown());
            let promise = self.cast(value, &shown);
            let is_one = self.body.emit(Op::PromiseOf { promise, value: None }, Type::I1);
            let (yes, next) = (self.body.block(), self.body.block());
            self.body.branch(is_one, yes, next);
            self.body.go_to(yes);
            let given = each(self, Settling::Promise(promise))?;
            self.leave_with(join, given);
            self.body.go_to(next);
        }
        let shapes = self.cx.thenables();
        if !shapes.is_empty() {
            let object = self.cast(value, &Type::Ptr);
            let is_one = self.is_thenable(object, &shapes, span)?;
            let yes = self.body.block();
            self.body.branch(is_one, yes, plain);
            self.body.go_to(yes);
            let promise = self.adopted(object, &shapes, span)?;
            let given = each(self, Settling::Promise(promise))?;
            self.leave_with(join, given);
            return Ok(());
        }
        self.body.jump(plain);
        Ok(())
    }

    /// The same for a value of a union type: only its members that may be one are looked at.
    fn promises_of_union(
        &mut self,
        value: Value,
        (plain, join, span): (BlockId, BlockId, Span),
        each: Each<'_, 'm, 'a>,
    ) -> Lower<()> {
        let ty = self.ty(value);
        let members = self.cx.members(&ty);
        let found = members.iter().enumerate().filter(|(_, member)| self.cx.may_be_promise(member));
        let found: Vec<(usize, Type)> = found.map(|(at, member)| (at, member.clone())).collect();
        let tag = self.tag(value);
        let blocks: Vec<BlockId> = found.iter().map(|_| self.body.block()).collect();
        let cases = found.iter().zip(&blocks).map(|((at, _), block)| (i64::from(index(*at)), to(*block)));
        let cases: Vec<(i64, Edge)> = cases.collect();
        self.body.end(Op::Switch { value: tag, default: to(plain), cases });
        for ((_, member), block) in found.iter().zip(blocks) {
            self.body.go_to(block);
            let inner = self.payload(value, member);
            self.promises_in(inner, (plain, join, span), each)?;
        }
        Ok(())
    }

    /// Whether `object` has a `then` to call; `shapes` are those that may have one.
    fn is_thenable(&mut self, object: Value, shapes: &[ShapeId], span: Span) -> Lower<Value> {
        let name = format!("{}#@thenable", self.cx.out.name);
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![Type::Ptr], Type::I1);
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                f.per_shape_of(params[0], shapes, span, |f, ty, id| {
                    let has =
                        if f.cx.then_of(id).is_some() { f.boolean(true) } else { f.holds_then(params[0], ty, id)? };
                    f.body.end(Op::Return(Some(has)));
                    Ok(())
                })?;
                let none = f.boolean(false);
                f.body.end(Op::Return(Some(none)));
                Ok(())
            })?;
        }
        Ok(self.call_op(Op::Call { function: name, args: vec![object] }, Type::I1))
    }

    /// Whether the field `then` of `object`, of the shape `id`, holds a function.
    fn holds_then(&mut self, object: Value, ty: &Type, id: ShapeId) -> Lower<Value> {
        let Some(slot) = self.slot_named(object, ty, id, THEN) else { return Ok(self.boolean(false)) };
        if slot.is_accessor {
            return Ok(self.boolean(true));
        }
        let (join, out) = self.join(Type::I1);
        if let Some(has) = self.is_there(&slot) {
            let (there, missing) = (self.body.block(), self.body.block());
            self.body.branch(has, there, missing);
            self.body.go_to(missing);
            let no = self.boolean(false);
            self.body.jump_with(join, no);
            self.body.go_to(there);
        }
        let held = self.present_in(&slot, Span::default())?;
        let is_function = self.holds(held, |member| matches!(member, Type::Closure(_)));
        self.body.jump_with(join, is_function);
        self.body.go_to(join);
        Ok(out)
    }

    /// The promise that stands for `object`, which has a `then` to call.
    fn adopted(&mut self, object: Value, shapes: &[ShapeId], span: Span) -> Lower<Value> {
        let Some(functions) = self.cx.program().thenables else { return self.fail(span, "a promise of no `then`") };
        let (function, signature) = self.function_of_promises(functions.adopted, span)?;
        let Some(Type::Closure(then)) = signature.params.first().cloned() else {
            return self.fail(span, "a `then` that is no function");
        };
        let then = self.closure_of("@then".to_owned(), (*then, Some(object)), span, |f, params| {
            let object = f.environment_itself();
            f.per_shape_of(object, shapes, span, |f, ty, id| {
                f.call_then(object, (ty, id), params, span)?;
                f.body.end(Op::Return(None));
                Ok(())
            })?;
            f.body.end(Op::Unreachable);
            Ok(())
        })?;
        Ok(self.call_op(Op::Call { function, args: vec![then] }, signature.ret))
    }

    /// The name and the signature of a function of `std/lang/promise.ts`.
    fn function_of_promises(&mut self, symbol: SymbolId, span: Span) -> Lower<(String, Signature)> {
        let (name, ty) = self.function_named(symbol, (&[], None), span)?;
        Ok((name, self.cx.signature_of(ty, span)?))
    }

    /// Calls the `then` of `object`, of the shape `id`, with the functions `settle`.
    fn call_then(&mut self, object: Value, (ty, id): (&Type, ShapeId), settle: &[Value], span: Span) -> Lower<()> {
        if let Some((key, owner, member)) = self.cx.then_of(id) {
            let ret = self.cx.member(owner, member, span)?.signature.ret;
            let ret = if ret == Type::Void { Type::Undefined } else { ret };
            let is_getter = member.kind == FunctionKind::Getter;
            let given = self.invoke(object, (key, member), if is_getter { &[] } else { settle }, (&ret, span))?;
            return if is_getter { self.call_held(given, settle, span) } else { Ok(()) };
        }
        let Some(slot) = self.slot_named(object, ty, id, THEN) else { return Ok(()) };
        let held = self.present_in(&slot, span)?;
        self.call_held(held, settle, span)
    }

    /// Calls the function that `held` is or holds with `settle`. It throws for any other value, and for a function in a
    /// property of type `unknown`, since nothing says how it is called (JD-051).
    fn call_held(&mut self, held: Value, settle: &[Value], span: Span) -> Lower<()> {
        match self.ty(held) {
            Type::Union(_) => {
                self.per_member(held, &Type::Undefined, |f, inner, _| {
                    f.call_held(inner, settle, span)?;
                    Ok(Some(f.undefined()))
                })?;
            }
            Type::Closure(signature) if Type::Closure(signature.clone()) != any_closure() => {
                let args = self.passed(settle, &signature.params, span)?;
                self.call_op(Op::CallIndirect { closure: held, args }, signature.ret);
            }
            _ => self.no_promise("a function of a known type"),
        }
        Ok(())
    }

    /// The object or the promise that a function made by `closure_of` has as its environment.
    fn environment_itself(&self) -> Value {
        // Such a function always has one.
        self.env.unwrap_or(Value(0))
    }

    /// `promise` as a `target`, whose value may be narrower when an object of the program or an `unknown` gave it.
    pub fn promise_as(&mut self, promise: Value, target: &Type, span: Span) -> Lower<Value> {
        if self.ty(promise) == *target { Ok(promise) } else { self.shown_promise(promise, target, span) }
    }

    /// `value`, of a union whose objects may be promises, as a `target`, which has the promise type `promise`. It throws
    /// when it holds another object: the method of a `Box<Promise<string>>` called through a `Box<unknown>`.
    pub fn told_promise(&mut self, value: Value, (promise, target): (&Type, &Type), span: Span) -> Lower<Value> {
        let given = self.per_promise(value, (target, span), &mut |f, given| match given {
            Settling::Promise(found) => {
                let shown = f.promise_as(found, promise, span)?;
                f.convert(shown, target, span).map(Some)
            }
            Settling::Plain(other) => {
                let other = f.per_member(other, target, |f, inner, member| {
                    if f.cx.fits(member, target) {
                        return f.convert(inner, target, span).map(Some);
                    }
                    f.is_no(kind_name(promise));
                    Ok(Some(f.never(target.clone())))
                })?;
                Ok(Some(other))
            }
        })?;
        given.map_or_else(|| self.fail(span, "a promise that nothing gives"), Ok)
    }

    /// `value`, an object that may have a `then`, as a `target`, which has the promise type `promise`.
    pub fn as_promise(&mut self, value: Value, promise: &Type, target: &Type, span: Span) -> Lower<Value> {
        let source = self.ty(value);
        let others = self.cx.members(target).into_iter().filter(|member| member != promise);
        let others: Vec<Type> = others.filter(|member| self.cx.fits(&source, member)).collect();
        let given = self.per_promise(value, (target, span), &mut |f, given| match given {
            Settling::Promise(found) => {
                let shown = f.promise_as(found, promise, span)?;
                f.convert(shown, target, span).map(Some)
            }
            Settling::Plain(value) => {
                if let Some(other) = others.first() {
                    let value = f.convert(value, other, span)?;
                    return f.convert(value, target, span).map(Some);
                }
                f.no_promise("a promise");
                Ok(None)
            }
        })?;
        given.map_or_else(|| self.fail(span, "an object as a promise"), Ok)
    }

    /// Throws for a value that is no `shown`, though the checker took it for one.
    fn no_promise(&mut self, shown: &str) {
        let shown = self.string(shown);
        self.call_runtime("rt_cast_fail", vec![shown]);
    }

    /// `value`, which turned out to be no promise, as a `target`; none, after throwing, when its type has a `then`.
    pub fn plain_as(&mut self, value: Value, target: &Type, span: Span) -> Lower<Option<Value>> {
        let ty = self.ty(value);
        let members = self.cx.members(&ty);
        let has_then = members.iter().any(|member| self.cx.may_have_then(member));
        if has_then && !members.iter().any(|member| self.cx.fits(member, target)) {
            self.no_promise("a promise");
            return Ok(None);
        }
        self.convert(value, target, span).map(Some)
    }

    /// Settles `made` at the same time as `value` when this one stands for an object of the program that has not
    /// settled it yet; gives whether it does.
    pub fn forward(&mut self, made: Value, value: Value, span: Span) -> Lower<Value> {
        let Some(functions) = self.cx.program().thenables else { return Ok(self.boolean(false)) };
        let (function, signature) = self.function_of_promises(functions.forwarded, span)?;
        let [shown, Type::Closure(resolve), Type::Closure(reject)] = signature.params.as_slice() else {
            return self.fail(span, "the functions that settle a promise");
        };
        let value = self.promise_as(value, shown, span)?;
        let name = format!("@resolve.{}", self.cx.identity(&self.ty(made)));
        let resolve = self.closure_of(name, ((**resolve).clone(), Some(made)), span, |f, params| {
            let promise = f.environment_itself();
            let value = match f.ty(promise) {
                Type::Promise(held) if *held != Type::Void => {
                    let value = f.taken(params[0], &held, true);
                    Some(f.convert(value, &held, span)?)
                }
                _ => None,
            };
            f.body.effect(Op::PromiseResolve { promise, value });
            f.body.end(Op::Return(None));
            Ok(())
        })?;
        let name = format!("@reject.{}", self.cx.identity(&self.ty(made)));
        let reject = self.closure_of(name, ((**reject).clone(), Some(made)), span, |f, params| {
            let promise = f.environment_itself();
            let error = f.payload(params[0], &Type::Ptr);
            f.body.effect(Op::PromiseReject { promise, error });
            f.body.end(Op::Return(None));
            Ok(())
        })?;
        Ok(self.call_op(Op::Call { function, args: vec![value, resolve, reject] }, signature.ret))
    }

    /// `object`, a pointer that may be null, as a `ty` or `undefined`.
    pub fn unless_null(&mut self, object: Value, ty: &Type, span: Span) -> Lower<Value> {
        let target = self.cx.union(&[ty.clone(), Type::Undefined]);
        let null = self.body.emit(Op::Null, Type::Null);
        let null = self.cast(null, &Type::Ptr);
        let is_null = self.compare(IntCond::Eq, object, null);
        let (join, out) = self.join(target.clone());
        let (missing, there) = (self.body.block(), self.body.block());
        self.body.branch(is_null, missing, there);
        self.body.go_to(missing);
        let none = self.undefined();
        let none = self.convert(none, &target, span)?;
        self.body.jump_with(join, none);
        self.body.go_to(there);
        let object = self.cast(object, ty);
        let object = self.convert(object, &target, span)?;
        self.body.jump_with(join, object);
        self.body.go_to(join);
        Ok(out)
    }
}
