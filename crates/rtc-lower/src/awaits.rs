//! `async` functions and `await`: the points where a function waits, which `async_sm` turns into a
//! state machine once the function is complete.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::Named;
use rtc_ir::inst::{ConvertOp, Region, UnaryOp};
use rtc_ir::{Op, Signature, Suspends, Type, Value};
use rtc_swc::ast::{CallExpr, Callee, Expr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;

use crate::body::to;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exceptions::Exit;
use crate::exprs::bare;
use crate::functions::Source;
use crate::promise_reads::CONVERTS;
use crate::thenables::Settling;

/// Where a promise that the analysis puts in `decision` goes: the heap when there is no arena.
pub(crate) fn place(decision: Decision) -> Region {
    if decision == Decision::Heap { Region::Heap } else { Region::Arena }
}

/// The functions that wait for what happens out of the core.
pub const OUTSIDE: [&str; 4] = ["coreWait", "timerWait", "cryptoStart", "callStart"];

impl ModuleCx<'_> {
    /// The checker's type of the value of a promise of the type `id`; none for any other type.
    pub fn promised(&self, id: TypeId) -> Option<TypeId> {
        self.shared.types.borrow().promised(id)
    }

    /// The type of the value of a promise declared as one of `id`: `void` when it holds nothing, and the value of the
    /// inner promise when it is one of another promise, which it follows.
    pub fn settled_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        let ty = self.value_type(id, span)?;
        let value = |ty: Type| if let Type::Promise(inner) = ty { *inner } else { ty };
        let members: Vec<Type> = self.members(&ty).into_iter().map(value).collect();
        Ok(self.settled_with(&members))
    }

    /// The type of the value of a promise that is settled with one of `values`.
    pub fn settled_with(&mut self, values: &[Type]) -> Type {
        let nothing = |ty: &Type| matches!(ty, Type::Undefined | Type::Void);
        if values.iter().all(nothing) {
            return Type::Void;
        }
        let held: Vec<Type> = values.iter().map(|ty| if nothing(ty) { Type::Undefined } else { ty.clone() }).collect();
        self.union(&held)
    }

    /// The type of the code of `source`, a method of an object literal used as one of type `asked`: its own when it is
    /// `async` or a generator and the result of `asked` is no promise nor an object of a generator.
    pub(crate) fn coroutine_type(&mut self, source: &Source<'_>, asked: TypeId) -> Lower<TypeId> {
        let Some(own) = self.program().coroutine_at(self.file, source.span) else { return Ok(asked) };
        let ret = self.signature_of(asked, source.span)?.ret;
        let is_given = if source.is_generator {
            ret != Type::Void
        } else {
            self.members(&ret).iter().any(|member| matches!(member, Type::Promise(_)))
        };
        Ok(if is_given { asked } else { self.concrete(own) })
    }

    /// Whether `expr` is a call of `Promise.all` or of `Promise.allSettled`, which make a tuple for the literal they take.
    fn is_joined(&self, expr: &Expr) -> bool {
        let Expr::Call(CallExpr { callee: Callee::Expr(callee), .. }) = bare(expr) else { return false };
        let model = &self.shared.model;
        let Some(Named::Function(function)) = model.named(self.file, callee) else { return false };
        matches!(model.core_member(function), Some("all" | "allSettled"))
    }
}

impl FunctionCx<'_, '_> {
    /// Notes that the function is `async`: what it returns settles its promise.
    pub fn begin_async(&mut self, span: Span) -> Lower<()> {
        let Type::Promise(value) = self.ret.clone() else {
            return self.fail(span, "an `async` function whose result is no promise");
        };
        self.ret = *value;
        self.wait_in(span)
    }

    /// Lets the function, or the top level of the module, at `span` wait.
    pub fn wait_in(&mut self, span: Span) -> Lower<()> {
        let decided = |kind| self.cx.region_of(kind, span).map(place);
        let suspends =
            Suspends { promise: Some(decided(AllocationKind::Promise)?), state: decided(AllocationKind::State)? };
        self.suspends = Some(suspends);
        Ok(())
    }

    /// The promise `value` where one of type `target` is asked for. It is the same one: `promise_reads` converts its
    /// value where something reads it.
    pub fn shown_promise(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let made = self.ty(value);
        if let Type::Promise(shown) = target
            && **shown != Type::Void
        {
            let key = format!("{made} to {target}");
            if !self.cx.adapters.contains_key(&key) {
                let name = format!("{}{CONVERTS}{}", self.cx.out.name, self.cx.adapters.len());
                self.cx.adapters.insert(key, name.clone());
                let signature = Signature::new(vec![made.clone()], (**shown).clone());
                crate::functions::emit(self.cx, name, span, &signature, None, |f, params| {
                    f.converted(params[0], span)
                })?;
            }
        }
        Ok(self.cast(value, target))
    }

    /// Returns the value of `promise` as the function gives it.
    fn converted(&mut self, promise: Value, span: Span) -> Lower<()> {
        let value = match self.ty(promise) {
            Type::Promise(ty) if *ty != Type::Void => {
                self.body.emit(Op::Unary { op: UnaryOp::PromiseValue, arg: promise }, *ty)
            }
            _ if !self.cx.fits(&Type::Undefined, &self.ret) => {
                // A promise that is never fulfilled goes where one of any value is asked for.
                self.end_unforeseen();
                return Ok(());
            }
            _ => self.undefined(),
        };
        let ret = self.ret.clone();
        let value = self.taken(value, &ret, true);
        let value = self.convert(value, &ret, span)?;
        self.body.end(Op::Return(Some(value)));
        Ok(())
    }

    /// Runs `expr`, whose value nobody reads. A promise given as an `object` may be settled with a value that is none:
    /// that is no error where the program only waits for it.
    pub fn unread(&mut self, expr: &Expr) -> Lower<()> {
        let Expr::Await(wait) = bare(expr) else { return self.expr(expr).map(|_| ()) };
        let ty = self.type_at(&wait.arg)?;
        if !self.cx.members(&ty).contains(&Type::Ptr) {
            return self.expr(expr).map(|_| ());
        }
        let value = self.expr(&wait.arg)?;
        let any = self.cx.unknown();
        self.wait_for(value, &any, expr.span()).map(|_| ())
    }

    /// The value of `await arg`, which is `expr`.
    pub fn awaited(&mut self, expr: &Expr, arg: &Expr) -> Lower<Value> {
        let value = self.expr(arg)?;
        let ty = self.type_at(expr)?;
        let given = self.wait_for(value, &ty, expr.span())?;
        if self.cx.tuple_size(&ty).is_some() && self.cx.is_joined(arg) {
            // Nothing else has the promise, so the tuple may become an array as a literal does.
            self.fresh.insert(given, Decision::Heap);
        }
        Ok(given)
    }

    /// Waits for `value` and gives what it is settled with, as a `target`. A value that is no promise also waits for
    /// the next microtask.
    pub fn wait_for(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let given = self.per_promise(value, (target, span), &mut |f, given| match given {
            Settling::Promise(promise) => {
                let settled = f.suspend(promise);
                if f.is_never(settled, target) {
                    f.end_unforeseen();
                    return Ok(None);
                }
                let is_told = f.cx.is_unknown(target) || !f.cx.is_unknown(&f.ty(settled));
                let settled = if is_told { settled } else { f.taken(settled, target, true) };
                f.convert(settled, target, span).map(Some)
            }
            Settling::Plain(value) => {
                f.next_microtask();
                f.plain_as(value, target, span)
            }
        })?;
        Ok(given.unwrap_or_else(|| {
            // The code after a promise that is always rejected is in no path.
            let next = self.body.block();
            self.body.go_to(next);
            self.body.block_param(next, target.clone())
        }))
    }

    /// Whether `settled`, the value of a promise, is that of one that is never fulfilled: it has none, and what waits
    /// for it needs a `target`.
    fn is_never(&self, settled: Value, target: &Type) -> bool {
        let of = self.ty(settled);
        of == Type::Undefined
            && !self.cx.is_unknown(target)
            && *target != Type::Void
            && !self.cx.members(target).iter().any(|member| self.cx.fits(&of, member))
    }

    /// Waits for `value`, which may be no promise, and drops what it is settled with.
    pub fn wait_until_settled(&mut self, value: Value, span: Span) -> Lower<()> {
        self.per_promise(value, (&Type::Undefined, span), &mut |f, given| {
            match given {
                Settling::Promise(promise) => {
                    f.suspend(promise);
                }
                Settling::Plain(_) => f.next_microtask(),
            }
            Ok(Some(f.undefined()))
        })?;
        Ok(())
    }

    /// The promise that the runtime settles without a value, as `function`, which takes the promise and then `args`: whole
    /// numbers and booleans.
    pub fn runtime_wait(&mut self, function: &str, args: &[&Expr]) -> Lower<Value> {
        let mut given = Vec::with_capacity(args.len());
        for arg in args {
            let value = self.expr(arg)?;
            given.push(match self.ty(value) {
                Type::I1 => self.body.emit(Op::Convert { op: ConvertOp::Uext, ty: Type::I8, arg: value }, Type::I8),
                Type::I64 => value,
                _ => self.whole(value),
            });
        }
        // The core keeps it until then, which no request ends.
        let op = Op::PromiseNew { region: Region::Heap, ty: Type::Void };
        let promise = self.body.emit(op, Type::promise(Type::Void));
        let object = self.cast(promise, &Type::Ptr);
        given.insert(0, object);
        self.call_runtime(function, given);
        Ok(promise)
    }

    /// The promise without a value of what another core sends, of a timer, which has a number and a delay, of the work
    /// of another thread or of an operation of a native module.
    pub fn outside_work(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        match (name, args) {
            ("coreWait", _) => self.runtime_wait("rt_core_wait", &[]),
            ("timerWait", _) => self.runtime_wait("rt_timer_wait", args),
            ("callStart", _) => self.slow_work("rt_call_start", args, span),
            _ => self.slow_work("rt_crypto_start", args, span),
        }
    }

    /// The promise without a value of the work that `function`, one of the runtime, starts with `args`.
    pub fn slow_work(&mut self, function: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let mut values = Vec::new();
        for arg in args {
            let value = self.expr(arg)?;
            values.push(match self.ty(value) {
                Type::Array(_) => self.cast(value, &Type::Ptr),
                Type::Ptr | Type::I32 | Type::I64 => value,
                ty => return self.fail(span, format!("a value of type {ty} for the runtime")),
            });
        }
        // The core keeps it until the work ends, which is not when a request does.
        let op = Op::PromiseNew { region: Region::Heap, ty: Type::Void };
        let promise = self.body.emit(op, Type::promise(Type::Void));
        values.insert(0, self.cast(promise, &Type::Ptr));
        self.call_runtime(function, values);
        Ok(promise)
    }

    /// Goes on in the next microtask.
    pub fn next_microtask(&mut self) {
        let region = self.suspends.map_or(Region::Heap, |suspends| suspends.state);
        let settled = self.body.emit(Op::PromiseNew { region, ty: Type::Void }, Type::promise(Type::Void));
        self.body.effect(Op::PromiseResolve { promise: settled, value: None });
        self.suspend(settled);
    }

    /// Waits for `promise` and gives its value, `undefined` when it has none.
    fn suspend(&mut self, promise: Value) -> Value {
        let next = self.body.block();
        let value = match self.ty(promise) {
            Type::Promise(ty) if *ty != Type::Void => Some(self.body.block_param(next, *ty)),
            _ => None,
        };
        self.body.end(Op::Suspend { promise, then: to(next) });
        self.body.go_to(next);
        value.unwrap_or_else(|| self.undefined())
    }

    /// Returns `value`, which is or may be a promise: the one of the function follows it, once every `finally` on the
    /// way out has run, and no `catch` of the function gets its error.
    pub fn return_promise(&mut self, value: Value, span: Span) -> Lower<()> {
        self.per_promise(value, (&Type::Undefined, span), &mut |f, given| {
            match given {
                Settling::Promise(promise) => f.follow_later(promise, span)?,
                Settling::Plain(value) => f.return_plain(value, span)?,
            }
            Ok(None)
        })?;
        Ok(())
    }

    /// Returns the value of `promise` once it is settled.
    fn follow_later(&mut self, promise: Value, span: Span) -> Lower<()> {
        let own = Type::promise(self.ret.clone());
        let is_any = matches!(self.ty(promise), Type::Promise(settled) if self.cx.is_unknown(&settled));
        let value = if is_any { self.promise_as(promise, &own, span)? } else { promise };
        let ty = self.ty(value);
        let Type::Promise(settled) = &ty else { return self.fail(span, "a value that is no promise") };
        let fits = self.cx.members(settled).iter().all(|value| self.cx.fits(value, &self.ret));
        if !matches!((&**settled, &self.ret), (Type::Void, _) | (_, Type::Void)) && !fits {
            return self.fail(span, format!("a promise of {settled} where the function gives {}", self.ret));
        }
        let known = self.followed.iter().position(|followed| *followed == ty);
        let index = known.unwrap_or_else(|| {
            self.followed.push(ty.clone());
            self.followed.len() - 1
        });
        self.leave_by(Exit::Follow(index), Some(value))
    }

    /// Returns once the promise `value` is settled, with its value or its error. ECMAScript calls the `then` of the
    /// promise in a microtask of its own, so the value comes one microtask later than that of an `await`.
    pub fn follow(&mut self, value: Option<Value>) -> Lower<()> {
        let handler = self.body.handler.take();
        if let Some(promise) = value {
            let ret = self.ret.clone();
            if self.cx.program().thenables.is_some() {
                // What an object with a `then` gives settles the promise of the function at once.
                let own = self.body.emit(Op::PromiseOwn, Type::promise(ret.clone()));
                let is_settled = self.forward(own, promise, Span::default())?;
                let (wait, next) = (self.body.block(), self.body.block());
                self.body.branch(is_settled, next, wait);
                self.body.go_to(wait);
                self.next_microtask();
                self.body.jump(next);
                self.body.go_to(next);
            } else {
                self.next_microtask();
            }
            let settled = self.suspend(promise);
            // Only a promise that is never fulfilled has a value that the function does not give.
            let of = self.cx.members(&self.ty(settled));
            if ret == Type::Void {
                self.body.end(Op::Return(None));
            } else if of.iter().any(|value| self.cx.fits(value, &ret)) {
                let value = self.convert(settled, &ret, Span::default())?;
                self.body.end(Op::Return(Some(value)));
            } else {
                self.end_unforeseen();
            }
        }
        self.body.handler = handler;
        Ok(())
    }
}
