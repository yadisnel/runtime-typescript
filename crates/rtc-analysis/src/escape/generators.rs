//! Generators in the escape analysis. The object of a generator keeps the function that goes on with its
//! body, and whoever has it may call that function at any time, so what the body gives and what its state holds live as
//! long as the core.

use rtc_swc::ast::{Expr, YieldExpr};

use crate::escape::forms::Form;
use crate::escape::graph::{Label, Level, Reason, Var};
use crate::escape::lower::Lower;
use crate::escape::ops::{AllocationKind, Argument, CallOp, CalleeOp, Join, Member, Op};

impl<'p> Lower<'_, 'p> {
    /// The state of a generator, and the object made with the function that goes on with it.
    pub fn generator_frame(&mut self) {
        let info = &self.model.functions[self.id];
        let state = self.site(info.node, AllocationKind::State);
        self.push(Op::Unknown(state));
        let made = self.model.program.generators.map(|f| if info.is_async { f.made_async } else { f.made });
        let object = self.run_known(made, state);
        let result = self.label(Label::Return);
        self.push(Op::Flow(object, result));
        self.keep(state);
        self.flow.frame = Some(state);
    }

    /// What the body gives to the caller, made by the function `yielded` or, at the end, by `ended`.
    pub fn given_to_caller(&mut self, value: Option<Var>, is_end: bool) {
        let made = self.model.program.generators.map(|f| if is_end { f.ended } else { f.yielded });
        let value = value.unwrap_or(self.global);
        let step = self.run_known(made, value);
        self.keep(value);
        self.keep(step);
    }

    /// The value of a `yield`: what the caller sends, which it raised when it called a function it does not know.
    pub fn yielded(&mut self, e: &'p YieldExpr) -> Var {
        let value = e.arg.as_ref().and_then(|arg| self.expr(arg));
        if e.delegate {
            let step = value.map(|function| self.step(function));
            let Some(step) = step else { return self.global };
            self.keep(step);
            return self.load(step);
        }
        self.given_to_caller(value, false);
        self.load(self.global)
    }

    /// The value of a step of what a `for await` goes over.
    pub fn awaited_element(&mut self, function: Option<Var>) -> Option<Var> {
        let step = self.step(function?);
        Some(self.load(step))
    }

    /// The step that `function` gives, or that the promise it gives is fulfilled with.
    fn step(&mut self, function: Var) -> Var {
        let nothing = Argument { value: self.global, spread: false, ty: None };
        let given = self.run_with(CalleeOp::Value(function), vec![nothing; 4]);
        let settled = self.load(given);
        let step = self.var();
        self.push(Op::Flow(given, step));
        self.push(Op::Flow(settled, step));
        step
    }

    fn run_known(&mut self, symbol: Option<rtc_types::ir::SymbolId>, argument: Var) -> Var {
        let function = symbol.and_then(|symbol| self.model.function_of(symbol));
        let callee = CalleeOp::Functions(function.into_iter().collect());
        self.run_with(callee, vec![Argument { value: argument, spread: false, ty: None }])
    }

    fn run_with(&mut self, callee: CalleeOp, arguments: Vec<Argument>) -> Var {
        let (thrown, result) = (self.thrown, self.var());
        let (this, named, rest, join) = (None, None, None, Join::Floating);
        self.push(Op::Call(CallOp {
            callees: vec![callee],
            this,
            named,
            arguments,
            rest,
            result,
            thrown,
            join,
            member: Member::Value,
            form: Form::Any,
            node: None,
        }));
        result
    }

    /// Something that nothing here knows may hold `value`.
    fn keep(&mut self, value: Var) {
        self.push(Op::Raise(value, Level::Core, Reason::Native, true));
    }

    /// The value of `expr`, which a generator returns.
    pub fn returned_by_generator(&mut self, expr: &'p Expr) {
        let value = self.expr(expr);
        self.given_to_caller(value, true);
    }
}
