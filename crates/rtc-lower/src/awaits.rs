//! `async` functions and `await` (009 FR-004, FR-005): the points where a function waits, which `async_sm` turns into a
//! state machine once the function is complete.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_ir::inst::Region;
use rtc_ir::{Op, Suspends, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;

use crate::body::to;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exceptions::Exit;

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
        let nothing = |ty: &Type| matches!(ty, Type::Undefined | Type::Void);
        if members.iter().all(nothing) {
            return Ok(Type::Void);
        }
        let held = members.into_iter().map(|ty| if nothing(&ty) { Type::Undefined } else { ty });
        let held: Vec<Type> = held.collect();
        Ok(self.union(&held))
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
        let place = |kind| {
            let decision = self.cx.region_of(kind, span)?;
            Ok(if decision == Decision::Heap { Region::Heap } else { Region::Arena })
        };
        let suspends = Suspends { promise: place(AllocationKind::Promise)?, state: place(AllocationKind::State)? };
        self.suspends = Some(suspends);
        Ok(())
    }

    /// Whether `value` is or may be a promise.
    pub fn has_promise(&self, value: Value) -> bool {
        self.cx.members(self.body.type_of(value)).iter().any(|ty| matches!(ty, Type::Promise(_)))
    }

    /// The value of `await arg`, which is `expr`.
    pub fn awaited(&mut self, expr: &Expr, arg: &Expr) -> Lower<Value> {
        let value = self.expr(arg)?;
        let ty = self.type_at(expr)?;
        self.wait_for(value, &ty, expr.span())
    }

    /// Waits for `value` and gives what it is settled with, as a `target`. A value that is no promise also waits for
    /// the next microtask.
    fn wait_for(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        match self.ty(value) {
            Type::Promise(_) => {
                let settled = self.suspend(value);
                self.convert(settled, target, span)
            }
            Type::Union(_) if self.has_promise(value) => {
                self.per_member(value, target, |f, inner, _| f.wait_for(inner, target, span).map(Some))
            }
            _ => {
                self.next_microtask();
                self.convert(value, target, span)
            }
        }
    }

    /// Goes on in the next microtask.
    fn next_microtask(&mut self) {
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
        let ty = self.ty(value);
        let Type::Promise(settled) = &ty else {
            self.per_member(value, &Type::Undefined, |f, inner, _| f.return_value(inner, span).map(|()| None))?;
            return Ok(());
        };
        if **settled != self.ret && self.ret != Type::Void && !self.cx.fits(settled, &self.ret) {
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
            self.next_microtask();
            let settled = self.suspend(promise);
            let ret = self.ret.clone();
            let value = if ret == Type::Void { None } else { Some(self.convert(settled, &ret, Span::default())?) };
            self.body.end(Op::Return(value));
        }
        self.body.handler = handler;
        Ok(())
    }
}
