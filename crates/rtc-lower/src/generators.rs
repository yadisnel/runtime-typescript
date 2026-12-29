//! Generators (009 FR-006). The body of one becomes a function that runs its parameters and gives another function, which
//! goes on with the body up to its next `yield` each time it is called; `async_sm` splits the body there. The classes
//! of `std/lang/generator.ts` keep that function and have the methods the program calls.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_ir::inst::FloatCond;
use rtc_ir::{Edge, Op, Signature, Suspends, Type, Value};
use rtc_swc::ast::{Expr, YieldExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{TypeId, well_known};
use rtc_types::ir::{Generators, SymbolId};

use crate::awaits::place;
use crate::body::{Var, to};
use crate::context::{FunctionCx, Lower};
use crate::coverage::Kind;
use crate::exceptions::Exit;
use crate::functions::{Code, Source, emit};

/// How the body goes on, as `std/lang/generator.ts` numbers it; any other number is an error to throw.
pub(crate) const NEXT: f64 = 0.0;
pub(crate) const RETURN: f64 = 1.0;
pub(crate) const THROW: f64 = 2.0;

/// What a function knows of the generator whose body it is.
#[derive(Clone, Debug)]
pub(crate) struct Turns {
    functions: Generators,
    /// The checker's types of the values, of the result, and of what `next` takes.
    pub arguments: [TypeId; 3],
    /// The signature of the function that goes on with the body.
    pub resume: Signature,
    /// In an `async` generator, the functions that get what it gives and an error that leaves it.
    told: Option<[Var; 2]>,
    pub span: Span,
}

/// The arguments of a call that goes on with the body.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Turn {
    pub how: Value,
    /// The value of the `yield`.
    pub sent: Value,
    /// What the caller returns.
    pub given: Value,
    /// What the caller throws.
    pub error: Value,
}

impl Turns {
    pub fn is_async(&self) -> bool {
        self.told.is_some()
    }
}

impl FunctionCx<'_, '_> {
    /// Lowers the body of the generator `source`, and the function the program calls, which makes its object.
    pub fn generator(&mut self, source: &Source<'_>, params: &[Value], types: &[TypeId]) -> Lower<()> {
        let span = source.span;
        let given = <[TypeId; 3]>::try_from(self.cx.given(span)).ok();
        let (Some(functions), Some(arguments)) = (self.cx.program().generators, given) else {
            return self.fail(span, "a generator of an unknown type");
        };
        let maker = if source.is_async { functions.made_async } else { functions.made };
        let (maker, signature) = self.generator_function(maker, &arguments, span)?;
        let Some(Type::Closure(resume)) = signature.params.first().cloned() else {
            return self.fail(span, "a generator without a body");
        };
        self.called(&resume, (maker, signature), span)?;
        let state = place(self.cx.region_of(AllocationKind::State, span)?);
        self.suspends = Some(Suspends { promise: None, state });
        self.parameters((&source.params, self.cx.keeps_rest(span)), params, types)?;
        self.ret = self.cx.settled_type(arguments[1], span)?;
        // The first call is always one of `next`, whose value is lost.
        let (_, rest) = self.stop(&resume, |then| Op::Begin { then })?;
        let told = <[Value; 2]>::try_from(rest).ok().map(|told| told.map(|value| self.kept(value)));
        self.turns = Some(Turns { functions, arguments, resume: *resume, told, span });
        if source.is_async { self.async_body(source) } else { self.body_of_generator(source) }
    }

    /// Makes this function the body, and adds the one the program calls for it, whose name and result it had: it gives
    /// `maker` the function that goes on with the body.
    fn called(&mut self, resume: &Signature, (maker, made): (String, Signature), span: Span) -> Lower<()> {
        let body = format!("{}.@body", self.name);
        let name = std::mem::replace(&mut self.name, body.clone());
        let resume = Type::Closure(Box::new(resume.clone()));
        let ret = std::mem::replace(&mut self.ret, resume.clone());
        let signature = Signature::new(self.body.param_types(), ret.clone());
        emit(self.cx, name, span, &signature, None, |f, params| {
            let resumed = f.call_op(Op::Call { function: body, args: params.to_vec() }, resume);
            let object = f.call_op(Op::Call { function: maker, args: vec![resumed] }, made.ret);
            let object = f.convert(object, &ret, span)?;
            f.body.end(Op::Return(Some(object)));
            Ok(())
        })
    }

    /// The name and the signature of a function of `std/lang/generator.ts`.
    fn generator_function(&mut self, symbol: SymbolId, given: &[TypeId], span: Span) -> Lower<(String, Signature)> {
        let (name, ty) = self.function_named(symbol, (given, None), span)?;
        Ok((name, self.cx.signature_of(ty, span)?))
    }

    /// Lowers the code, which begins at the first call of `next`.
    fn body_of_generator(&mut self, source: &Source<'_>) -> Lower<()> {
        let Code::Statements(stmts) = source.code else { return self.fail(source.span, "a generator arrow") };
        self.covered(Kind::Function, source.span);
        self.block(stmts)?;
        self.end_of_code(source.span)
    }

    /// The same for an `async` generator: an error that leaves the code goes to the function that takes it.
    fn async_body(&mut self, source: &Source<'_>) -> Lower<()> {
        let (failed, error) = self.join(Type::Ptr);
        let outer = self.body.handler.replace(failed);
        self.body_of_generator(source)?;
        self.body.handler = outer;
        self.body.go_to(failed);
        if let Some([_, fail]) = self.turns.as_ref().and_then(|turns| turns.told) {
            self.tell(fail, error, source.span)?;
        }
        self.body.end(Op::Return(None));
        Ok(())
    }

    /// Ends the call that goes on with the body with `op`, and begins the code of the next one; gives its arguments and
    /// those that follow them.
    fn stop(&mut self, resume: &Signature, op: impl FnOnce(Edge) -> Op) -> Lower<(Turn, Vec<Value>)> {
        let next = self.body.block();
        let given: Vec<Value> = resume.params.iter().map(|ty| self.body.block_param(next, ty.clone())).collect();
        self.body.end(op(to(next)));
        self.body.go_to(next);
        match given.as_slice() {
            [how, sent, given, error, rest @ ..] => {
                Ok((Turn { how: *how, sent: *sent, given: *given, error: *error }, rest.to_vec()))
            }
            _ => self.fail(self.source, "a generator that goes on in another way"),
        }
    }

    /// A variable with `value`.
    pub fn kept(&mut self, value: Value) -> Var {
        let var = self.body.var(self.ty(value));
        self.body.set(var, value);
        var
    }

    /// Calls the function in `closure` with `value`.
    fn tell(&mut self, closure: Var, value: Value, span: Span) -> Lower<()> {
        let closure = self.body.get(closure);
        let Type::Closure(signature) = self.ty(closure) else {
            return self.fail(span, "a generator that tells nothing");
        };
        let args = self.passed(&[value], &signature.params, span)?;
        self.call_op(Op::CallIndirect { closure, args }, signature.ret);
        Ok(())
    }

    /// The object that `function`, one of `std/lang/generator.ts`, makes with `value` for the caller.
    fn made_step(&mut self, turns: &Turns, function: SymbolId, value: Value) -> Lower<Value> {
        let (function, signature) = self.generator_function(function, &turns.arguments[..2], turns.span)?;
        let args = self.passed(&[value], &signature.params, turns.span)?;
        Ok(self.call_op(Op::Call { function, args }, signature.ret))
    }

    /// Ends the body with `value`, the one of the function when it has one.
    pub fn end_code(&mut self, value: Option<Value>) -> Lower<()> {
        let Some(turns) = self.turns.clone() else {
            self.body.end(Op::Return(value));
            return Ok(());
        };
        let handler = self.body.handler.take();
        let value = value.unwrap_or_else(|| self.undefined());
        let step = self.made_step(&turns, turns.functions.ended, value)?;
        if let Some([tell, _]) = turns.told {
            self.tell(tell, step, turns.span)?;
            self.body.end(Op::Return(None));
        } else {
            self.body.end(Op::Return(Some(step)));
        }
        self.body.handler = handler;
        Ok(())
    }

    /// The value of `yield value`, which is `expr`.
    pub fn yield_expr(&mut self, expr: &Expr, yielded: &YieldExpr) -> Lower<Value> {
        let span = expr.span();
        let Some(turns) = self.turns.clone() else { return self.fail(span, "a `yield` out of a generator") };
        if let Some(source) = yielded.arg.as_ref().filter(|_| yielded.delegate) {
            return self.delegate(expr, &turns, source);
        }
        let value = match &yielded.arg {
            Some(arg) => self.expr(arg)?,
            None => self.undefined(),
        };
        let value = if turns.is_async() {
            let ty = self.cx.value_type(turns.arguments[0], span)?;
            self.wait_for(value, &ty, span)?
        } else {
            value
        };
        let turn = self.give(&turns, value)?;
        self.do_as_asked(&turn, span)?;
        // Without a declared type nothing says what the value is, and the program does not use it.
        if self.checked(expr)? == well_known::ERROR {
            return Ok(self.undefined());
        }
        let ty = self.type_at(expr)?;
        let sent = self.taken(turn.sent, &ty, true);
        self.convert(sent, &ty, span)
    }

    /// Gives `value` to the caller; the arguments of the next call.
    fn give(&mut self, turns: &Turns, value: Value) -> Lower<Turn> {
        let step = self.made_step(turns, turns.functions.yielded, value)?;
        self.give_step(turns, step)
    }

    /// Gives `step`, an object with the value, to the caller; the arguments of the next call.
    pub fn give_step(&mut self, turns: &Turns, step: Value) -> Lower<Turn> {
        let tell = turns.told.map(|[tell, _]| self.body.get(tell));
        let (turn, rest) = self.stop(&turns.resume, |then| Op::Yield { value: step, tell, then })?;
        for (var, value) in turns.told.into_iter().flatten().zip(rest) {
            self.body.set(var, value);
        }
        Ok(turn)
    }

    /// Leaves by a `return` or an error of the caller; the code goes on here after a `next`.
    fn do_as_asked(&mut self, turn: &Turn, span: Span) -> Lower<()> {
        let (next, other) = (self.body.block(), self.body.block());
        let is_next = self.is_how(turn.how, NEXT);
        self.body.branch(is_next, next, other);
        self.body.go_to(other);
        let (returns, throws) = (self.body.block(), self.body.block());
        let is_return = self.is_how(turn.how, RETURN);
        self.body.branch(is_return, returns, throws);
        self.body.go_to(returns);
        self.end_with(turn.given, span)?;
        self.body.go_to(throws);
        self.raise(turn.error, span)?;
        self.body.go_to(next);
        Ok(())
    }

    /// Whether `how` is the number `one`.
    pub fn is_how(&mut self, how: Value, one: f64) -> Value {
        let one = self.number(one);
        self.body.emit(Op::Fcmp { cond: FloatCond::Eq, args: [how, one] }, Type::I1)
    }

    /// Leaves the body as a `return` of the caller does, with `given`. It may be `undefined` where the generator returns
    /// something else: what closes an iterator gives nothing.
    pub fn end_with(&mut self, given: Value, span: Span) -> Lower<()> {
        let Some(turns) = self.turns.clone() else { return self.fail(span, "the end of a generator") };
        let ty = self.ended_type(&turns, span)?;
        let given = if turns.is_async() { self.wait_for(given, &ty, span)? } else { given };
        let given = self.taken(given, &ty, true);
        let given = self.convert(given, &ty, span)?;
        self.leave_by(Exit::Ended, Some(given))
    }

    /// The type of what the caller may end the generator with.
    pub fn ended_type(&mut self, turns: &Turns, span: Span) -> Lower<Type> {
        let (_, signature) = self.generator_function(turns.functions.ended, &turns.arguments[..2], span)?;
        let ty = signature.params.into_iter().next();
        ty.map_or_else(|| self.fail(span, "the value of a generator"), Ok)
    }
}
