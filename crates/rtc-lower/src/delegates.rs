//! `yield*` and `for await` (009 FR-006, FR-007). Linking makes what they go over a function of
//! `std/lang/generator.ts`, which takes how the code goes on and gives the next step of the iterator.

use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{Expr, ForOfStmt};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{TypeId, well_known};

use crate::body::Var;
use crate::context::{FunctionCx, Lower};
use crate::exceptions::Exit;
use crate::generators::{NEXT, RETURN, THROW, Turn, Turns};

/// The place of what the caller returns among the parameters of the functions that go on.
const GIVEN: usize = 2;

/// An iterator that a `yield*` or a `for await` goes over.
struct Steps {
    /// The function that gives each step, or a promise of it.
    function: Value,
    /// The checker's types of a step.
    types: Vec<TypeId>,
    waits: bool,
    span: Span,
}

/// How the next step is asked for, in variables.
#[derive(Clone, Copy)]
struct Asked {
    how: Var,
    sent: Var,
    given: Var,
    error: Var,
}

impl FunctionCx<'_, '_> {
    /// The iterator that `source`, a call of one of the functions, goes over.
    fn steps(&mut self, source: &Expr) -> Lower<Steps> {
        let span = source.span();
        let ty = self.checked(source)?;
        let function = self.expr(source)?;
        let Some(result) = self.cx.result_of(ty) else { return self.fail(span, "the values of this value") };
        let promised = self.cx.promised(result);
        let types = self.cx.type_members(promised.map_or(result, |step| self.cx.concrete(step)));
        Ok(Steps { function, types, waits: promised.is_some(), span })
    }

    /// The step that `steps` gives for `turn`.
    fn next_step(&mut self, steps: &Steps, turn: Turn) -> Lower<Value> {
        let Type::Closure(signature) = self.ty(steps.function) else {
            return self.fail(steps.span, "the steps of this value");
        };
        let values = [turn.how, turn.sent, turn.given, turn.error];
        let args = self.passed(&values, &signature.params, steps.span)?;
        let step = self.call_op(Op::CallIndirect { closure: steps.function, args }, signature.ret);
        if steps.waits { self.wait_for(step, &Type::Ptr, steps.span) } else { Ok(step) }
    }

    /// The turn that asks for a step as `how` says, with nothing else.
    fn plain_turn(&mut self, how: f64) -> Turn {
        let how = self.number(how);
        let nothing = self.undefined();
        Turn { how, sent: nothing, given: nothing, error: nothing }
    }

    /// Goes to `ended` when `step` is the last one.
    fn unless_last(&mut self, steps: &Steps, step: Value, ended: rtc_ir::BlockId) -> Lower<()> {
        if self.cx.properties(&steps.types, "done").is_empty() {
            return Ok(());
        }
        let done = self.read_property(step, &steps.types, "done", steps.span)?;
        let done = self.truthy(done, steps.span)?;
        let more = self.body.block();
        self.body.branch(done, ended, more);
        self.body.go_to(more);
        Ok(())
    }

    /// The checker's types of the values in the steps of `steps`: those of the end when `is_last`.
    fn step_values(&self, steps: &Steps, is_last: bool) -> (Vec<TypeId>, Vec<TypeId>) {
        let other = if is_last { well_known::FALSE } else { well_known::TRUE };
        let is_it = |ty: &TypeId| {
            let done = self.cx.properties(&[*ty], "done");
            let is_other = done.iter().any(|p| p.ty == other) || (is_last && done.is_empty());
            !is_other
        };
        let of: Vec<TypeId> = steps.types.iter().copied().filter(is_it).collect();
        let values = self.cx.properties(&of, "value").into_iter().map(|p| p.ty).collect();
        (of, values)
    }

    /// The value in `step`, one of `of`.
    fn value_in(&mut self, step: Value, of: &[TypeId], span: Span) -> Lower<Value> {
        if self.cx.properties(of, "value").is_empty() {
            return Ok(self.undefined());
        }
        self.read_property(step, of, "value", span)
    }

    /// The value of `yield* source`, which is `expr`: what its iterator gives goes to the caller as it is, and what the
    /// caller asks for goes to the iterator.
    pub fn delegate(&mut self, expr: &Expr, turns: &Turns, source: &Expr) -> Lower<Value> {
        let steps = self.steps(source)?;
        let asked = self.asked(turns)?;
        let (head, ended) = (self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        let turn = Turn {
            how: self.body.get(asked.how),
            sent: self.body.get(asked.sent),
            given: self.body.get(asked.given),
            error: self.body.get(asked.error),
        };
        let (passed, withheld) = self.passed_on(&steps, turn)?;
        let step = self.next_step(&steps, passed)?;
        self.unless_last(&steps, step, ended)?;
        let next = self.give_step(turns, step)?;
        self.ask(asked, &next, turns, steps.span)?;
        self.body.jump(head);
        self.body.go_to(ended);
        let value = self.last_value(&steps, step)?;
        let (returns, goes_on) = (self.body.block(), self.body.block());
        let is_return = self.is_how(turn.how, RETURN);
        self.body.branch(is_return, returns, goes_on);
        self.body.go_to(returns);
        self.end_after(turns, value, withheld.map(|withheld| (withheld, turn.given)), steps.span)?;
        self.body.go_to(goes_on);
        if self.checked(expr)? == well_known::ERROR {
            return Ok(self.undefined());
        }
        let ty = self.type_at(expr)?;
        let value = self.taken(value, &ty, true);
        self.convert(value, &ty, steps.span)
    }

    /// The value in `step`, the last one, which has none when the iterator was closed.
    fn last_value(&mut self, steps: &Steps, step: Value) -> Lower<Value> {
        let (of, _) = self.step_values(steps, true);
        let given = match self.ty(steps.function) {
            Type::Closure(signature) => signature.params.into_iter().nth(GIVEN),
            _ => None,
        };
        match given.filter(|_| !self.cx.properties(&of, "value").is_empty()) {
            Some(ty) => self.read_property_as(step, (&of, "value"), (&ty, steps.span)),
            None => Ok(self.undefined()),
        }
    }

    /// `turn` for the iterator of `steps`, and whether it goes without what the caller returns: the result of the iterator
    /// may be of another type than that of the generator.
    fn passed_on(&mut self, steps: &Steps, turn: Turn) -> Lower<(Turn, Option<Value>)> {
        let Type::Closure(signature) = self.ty(steps.function) else { return Ok((turn, None)) };
        let Some(ty) = signature.params.get(GIVEN) else { return Ok((turn, None)) };
        let Some(withheld) = self.is_unfit(turn.given, ty) else { return Ok((turn, None)) };
        let (join, given) = self.join(ty.clone());
        let (without, with) = (self.body.block(), self.body.block());
        self.body.branch(withheld, without, with);
        self.body.go_to(without);
        let nothing = self.undefined();
        let nothing = self.convert(nothing, ty, steps.span)?;
        self.body.jump_with(join, nothing);
        self.body.go_to(with);
        let value = self.taken(turn.given, ty, true);
        let value = self.convert(value, ty, steps.span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok((Turn { given, ..turn }, Some(withheld)))
    }

    /// Ends the generator once its caller closed it and its iterator ended with `value`. The iterator gives back what
    /// it was given, so without a value it stands for what it did not get: `withheld` says when, and what that was.
    fn end_after(&mut self, turns: &Turns, value: Value, withheld: Option<(Value, Value)>, span: Span) -> Lower<()> {
        let result = self.ended_type(turns, span)?;
        if let Some((is_withheld, given)) = withheld {
            let (asks, own, next) = (self.body.block(), self.body.block(), self.body.block());
            self.body.branch(is_withheld, asks, next);
            self.body.go_to(asks);
            let is_nothing = self.holds(value, |member| *member == Type::Undefined);
            self.body.branch(is_nothing, own, next);
            self.body.go_to(own);
            let given = self.convert(given, &result, span)?;
            self.leave_by(Exit::Ended, Some(given))?;
            self.body.go_to(next);
        }
        let value = self.taken(value, &result, true);
        let value = self.convert(value, &result, span)?;
        self.leave_by(Exit::Ended, Some(value))
    }

    /// The first turn of a `yield*`: a `next` without a value.
    fn asked(&mut self, turns: &Turns) -> Lower<Asked> {
        let first = self.plain_turn(NEXT);
        let mut vars = Vec::new();
        for (value, ty) in [first.how, first.sent, first.given, first.error].into_iter().zip(&turns.resume.params) {
            let value = self.convert(value, ty, turns.span)?;
            vars.push(self.kept(value));
        }
        let [how, sent, given, error] = vars[..] else { return self.fail(turns.span, "a generator") };
        Ok(Asked { how, sent, given, error })
    }

    /// Asks for the next step as the caller asked in `turn`. An `async` generator waits first for what it returns, whose
    /// error is thrown instead.
    fn ask(&mut self, asked: Asked, turn: &Turn, turns: &Turns, span: Span) -> Lower<()> {
        let pairs =
            [(asked.how, turn.how), (asked.sent, turn.sent), (asked.given, turn.given), (asked.error, turn.error)];
        for (var, value) in pairs {
            self.body.set(var, value);
        }
        if !turns.is_async() {
            return Ok(());
        }
        let (returns, next) = (self.body.block(), self.body.block());
        let is_return = self.is_how(turn.how, RETURN);
        self.body.branch(is_return, returns, next);
        self.body.go_to(returns);
        let (failed, error) = self.join(Type::Ptr);
        let outer = self.body.handler.replace(failed);
        let ty = self.ended_type(turns, span)?;
        let settled = self.wait_for(turn.given, &ty, span)?;
        self.body.handler = outer;
        let kept = self.convert(settled, &turns.resume.params[GIVEN], span)?;
        self.body.set(asked.given, kept);
        self.body.jump(next);
        self.body.go_to(failed);
        let throws = self.number(THROW);
        self.body.set(asked.how, throws);
        let error = self.convert(error, &turns.resume.params[3], span)?;
        self.body.set(asked.error, error);
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Runs `body` with each value of the iterator of a `for await`, and the checker's types of the value. What stops
    /// before the end, or throws, closes the iterator and waits until it is closed.
    pub fn each_awaited(
        &mut self,
        stmt: &ForOfStmt,
        body: impl FnOnce(&mut Self, Value, &[TypeId], rtc_ir::BlockId, rtc_ir::BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let steps = self.steps(&stmt.right)?;
        let (head, exit, stopped) = (self.body.block(), self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        let turn = self.plain_turn(NEXT);
        let step = self.next_step(&steps, turn)?;
        self.unless_last(&steps, step, exit)?;
        let (of, types) = self.step_values(&steps, false);
        let value = self.value_in(step, &of, steps.span)?;
        self.with_cleanup(
            |f| {
                body(f, value, &types, head, stopped)?;
                f.body.jump(head);
                Ok(())
            },
            |f, error| f.close_steps(&steps, error),
        )?;
        self.body.go_to(stopped);
        self.close_steps(&steps, None)?;
        self.body.jump(exit);
        self.body.go_to(exit);
        Ok(())
    }

    /// Closes the iterator; on the way out by `error`, what closing it throws is lost.
    fn close_steps(&mut self, steps: &Steps, error: Option<Value>) -> Lower<()> {
        let turn = self.plain_turn(RETURN);
        let Some(error) = error else { return self.next_step(steps, turn).map(drop) };
        let (failed, _) = self.join(Type::Ptr);
        let closed = self.body.block();
        let outer = self.body.handler.replace(failed);
        self.next_step(steps, turn)?;
        self.body.jump(closed);
        self.body.handler = outer;
        self.body.go_to(failed);
        self.body.end(Op::Throw(error));
        self.body.go_to(closed);
        Ok(())
    }
}
