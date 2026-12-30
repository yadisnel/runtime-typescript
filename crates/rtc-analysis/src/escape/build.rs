//! Builds the connection graph of a function from its operations and the summaries of what it calls. The calls of a
//! function value are resolved as the graph grows: a value may be a function made here, one the callers give, or one
//! nothing is known of.

use std::collections::{BTreeMap, BTreeSet};

use crate::escape::graph::{Graph, Holder, Label, Level, Place, Reason, Target, Var};
use crate::escape::lower_calls::rest_position;
use crate::escape::ops::{Argument, CallOp, CalleeOp, Flow, Join, Op};
use crate::escape::summary::Summary;
use crate::model::{FunctionId, FunctionKind, Model};
use crate::natives::{Arguments, Callback, Native, Returned};

/// The graph of a function, with what the second phase asks of it.
#[derive(Clone, Debug, Default)]
pub struct Built {
    /// The graph.
    pub graph: Graph,
    /// The nodes its callers see.
    pub labels: BTreeMap<Label, Var>,
    /// The calls of functions of the program: each callee with the node its places are in this graph.
    pub invocations: Vec<(FunctionId, BTreeMap<Place, Var>)>,
    /// The function values its callers give that it calls.
    pub callbacks: BTreeMap<Holder, Given>,
    /// The functions that code not known may call.
    pub leaked: BTreeSet<FunctionId>,
}

/// What a function gives to a function value that it calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Given {
    /// The most arguments.
    pub count: usize,
    /// The position of the array of the rest ones.
    pub rest: Option<usize>,
}

/// A call of a function of the program, with the node of each of its labels.
struct Invocation {
    id: FunctionId,
    nodes: BTreeMap<Label, Var>,
    /// The invocation of a call of the function of the graph that this one is inside of, by index: itself for one of them.
    root: usize,
}

struct Builder<'m, 'p> {
    model: &'m Model<'p>,
    flow: &'m Flow,
    summaries: &'m [Summary],
    built: Built,
    calls: Vec<CallOp>,
    /// The invocation whose callee makes a call, by index, for those the function does not make itself.
    within: BTreeMap<usize, usize>,
    invocations: Vec<Invocation>,
    /// The first invocation of each function under each call of the function of the graph.
    under: BTreeMap<(usize, FunctionId), usize>,
    /// What each call already runs.
    done: BTreeSet<(usize, Target)>,
    changed: bool,
}

/// The graph of the function whose operations are `flow`.
pub fn build(model: &Model<'_>, flow: &Flow, summaries: &[Summary]) -> Built {
    let mut builder = Builder {
        model,
        flow,
        summaries,
        built: Built::default(),
        calls: Vec::new(),
        within: BTreeMap::new(),
        invocations: Vec::new(),
        under: BTreeMap::new(),
        done: BTreeSet::new(),
        changed: true,
    };
    for _ in 0..flow.vars {
        builder.built.graph.node();
    }
    for (label, var) in &flow.labels {
        builder.add_label(*label, *var);
    }
    for op in &flow.ops {
        if let Op::Bare(var) = op {
            builder.built.graph.set_bare(*var);
        }
    }
    builder.operations();
    while std::mem::take(&mut builder.changed) {
        builder.built.graph.spread_targets();
        let mut index = 0;
        while index < builder.calls.len() {
            let call = builder.calls[index].clone();
            builder.call(index, &call);
            index += 1;
        }
    }
    builder.suspended();
    builder.leaks();
    builder.built
}

impl Builder<'_, '_> {
    fn graph(&mut self) -> &mut Graph {
        &mut self.built.graph
    }

    fn add_label(&mut self, label: Label, var: Var) {
        self.built.labels.insert(label, var);
        let content = self.graph().content(var);
        for (node, content) in [(var, false), (content, true)] {
            let place = Place { label, content };
            if place.holder().is_some() {
                self.graph().target(node, Target::Interface(place));
            } else if matches!(label, Label::CallbackReturn(_) | Label::CallbackThrow(_)) {
                self.graph().target(node, Target::Unknown);
            }
        }
        self.changed = true;
    }

    fn label(&mut self, label: Label) -> Var {
        if let Some(var) = self.built.labels.get(&label) {
            return *var;
        }
        let var = self.graph().node();
        self.add_label(label, var);
        var
    }

    fn operations(&mut self) {
        for op in &self.flow.ops {
            match op {
                Op::Flow(from, to) => {
                    self.graph().flow(*from, *to);
                }
                Op::Store { value, object } => {
                    let held = self.graph().content(*object);
                    self.graph().flow(*value, held);
                }
                Op::Load { object, into } => {
                    let held = self.graph().content(*object);
                    self.graph().flow(held, *into);
                }
                Op::Hold(held, holder) => {
                    self.graph().hold(*held, *holder);
                }
                Op::Raise(var, level, reason, deep) => {
                    if *deep {
                        self.graph().raise_all(*var, *level, *reason);
                    } else {
                        self.graph().raise(*var, *level, *reason);
                    }
                }
                Op::Function(var, id) => {
                    self.graph().target(*var, Target::Function(*id));
                }
                Op::Unknown(var) => {
                    let held = self.graph().content(*var);
                    self.graph().target(*var, Target::Unknown);
                    self.graph().target(held, Target::Unknown);
                }
                Op::Bare(_) => {}
                Op::Call(call) => self.calls.push(call.clone()),
            }
        }
    }

    /// The node here of what a nested function captures: a variable of this function, or one it captures too.
    fn outer(&mut self, label: Label) -> Var {
        let Label::Captured(symbol) = label else { return self.label(label) };
        match self.flow.variables.get(&symbol) {
            Some(var) => *var,
            None => self.label(label),
        }
    }

    fn call(&mut self, index: usize, call: &CallOp) {
        for callee in &call.callees {
            match callee {
                CalleeOp::Functions(ids) => {
                    for id in ids {
                        self.run(index, call, call.named, Target::Function(*id));
                    }
                }
                CalleeOp::Value(var) => {
                    for target in self.built.graph.targets(*var).clone() {
                        self.run(index, call, Some(*var), target);
                    }
                }
                CalleeOp::Native(native) => self.native(index, call, *native),
            }
        }
    }

    /// Runs `target`, a function that the value `callee` may be.
    fn run(&mut self, index: usize, call: &CallOp, callee: Option<Var>, target: Target) {
        if !self.done.insert((index, target)) {
            return;
        }
        self.changed = true;
        match target {
            Target::Function(id) => match self.running(index, id) {
                Some(invocation) => self.run_again(invocation, call, callee),
                None => self.invoke(index, id, call, callee),
            },
            Target::Settle(promise) => {
                for argument in &call.arguments {
                    let held = self.graph().content(promise);
                    self.graph().flow(argument.value, held);
                }
            }
            Target::Interface(place) => match place.holder() {
                Some(holder) => self.callback(holder, call),
                None => self.unknown(call),
            },
            Target::Unknown => self.unknown(call),
        }
    }

    /// A call of a function nothing is known of: it may keep what it gets and return what lives as long as the core.
    fn unknown(&mut self, call: &CallOp) {
        for argument in call.arguments.iter().map(|a| a.value).chain(call.this) {
            self.graph().raise_all(argument, Level::Core, Reason::UnknownCall);
        }
        self.anything(call.result, Reason::UnknownCall);
        self.anything(call.thrown, Reason::UnknownCall);
    }

    /// `var` may be any value: what it holds may be an object of the core.
    fn anything(&mut self, var: Var, reason: Reason) {
        let held = self.graph().content(var);
        self.graph().raise(held, Level::Core, reason);
        self.graph().target(var, Target::Unknown);
        self.graph().target(held, Target::Unknown);
    }

    /// A call of a function value the callers give: they resolve it.
    fn callback(&mut self, holder: Holder, call: &CallOp) {
        if self.built.callbacks.get(&holder).is_some_and(|given| given.rest != call.rest) {
            // It is called as functions of two types, so its callers do not know what a position is.
            return self.unknown(call);
        }
        for (position, argument) in call.arguments.iter().enumerate() {
            let to = self.label(Label::CallbackArgument(holder, position));
            self.graph().flow(argument.value, to);
        }
        let given = self.built.callbacks.entry(holder).or_default();
        *given = Given { count: given.count.max(call.arguments.len()), rest: call.rest };
        for (label, into) in [(Label::CallbackReturn(holder), call.result), (Label::CallbackThrow(holder), call.thrown)]
        {
            let given = self.label(label);
            self.graph().flow(given, into);
        }
    }

    /// The invocation of function `id` under the same call of the function of the graph as the call `index`, which is
    /// inside an invocation.
    fn running(&self, index: usize, id: FunctionId) -> Option<usize> {
        let root = self.invocations[*self.within.get(&index)?].root;
        self.under.get(&(root, id)).copied()
    }

    /// One more call of a function under one call of the function of the graph: it has the nodes of the first, so that
    /// a function that calls itself through its arguments has an end, and functions that take functions are not
    /// followed along every path between them, whose number grows with the power of their depth.
    fn run_again(&mut self, invocation: usize, call: &CallOp, callee: Option<Var>) {
        let (id, nodes) = (self.invocations[invocation].id, self.invocations[invocation].nodes.clone());
        self.keep_environment(callee, self.model.functions[id].is_generator, nodes.get(&Label::Task).copied());
        if let (Some(this), Some(to)) = (call.this, nodes.get(&Label::This)) {
            self.graph().flow(this, *to);
        }
        self.pass(id, call, &nodes);
        for (label, into) in [(Label::Return, call.result), (Label::Throw, call.thrown)] {
            if let Some(from) = nodes.get(&label) {
                self.graph().flow(*from, into);
            }
        }
    }

    /// Runs function `id` with the arguments of `call`: its summary, with its places at the nodes of this graph.
    fn invoke(&mut self, index: usize, id: FunctionId, call: &CallOp, callee: Option<Var>) {
        let summary = &self.summaries[id];
        let info = &self.model.functions[id];
        let mut nodes: BTreeMap<Label, Var> = BTreeMap::new();
        for label in summary.labels() {
            let node = match label {
                Label::This if info.kind == FunctionKind::Arrow => self.label(Label::This),
                Label::This => call.this.unwrap_or_else(|| self.graph().node()),
                Label::Captured(_) => self.outer(label),
                Label::Return => call.result,
                Label::Throw => call.thrown,
                Label::Task => self.task(call.join),
                Label::Param(_) | Label::CallbackArgument(..) | Label::CallbackReturn(_) | Label::CallbackThrow(_) => {
                    self.graph().node()
                }
            };
            nodes.insert(label, node);
        }
        self.keep_environment(callee, info.is_generator, nodes.get(&Label::Task).copied());
        self.pass(id, call, &nodes);
        let mut places = BTreeMap::new();
        for (label, node) in &nodes {
            places.insert(Place { label: *label, content: false }, *node);
            places.insert(Place { label: *label, content: true }, self.graph().content(*node));
        }
        summary.apply(self.graph(), &places);
        let invocation = self.invocations.len();
        let root = self.within.get(&index).map_or(invocation, |within| self.invocations[*within].root);
        self.invocations.push(Invocation { id, nodes: nodes.clone(), root });
        self.under.insert((root, id), invocation);
        self.given_calls(invocation, &summary.callbacks(), &nodes, &places);
        self.built.invocations.push((id, places));
    }

    /// The calls that an invocation makes of the functions its caller gives.
    fn given_calls(
        &mut self,
        invocation: usize,
        callbacks: &[(Holder, Given)],
        nodes: &BTreeMap<Label, Var>,
        places: &BTreeMap<Place, Var>,
    ) {
        for (holder, Given { count, rest }) in callbacks.iter().copied() {
            let argument = |i| nodes.get(&Label::CallbackArgument(holder, i)).copied();
            let arguments = (0..count).filter_map(argument).enumerate();
            let arguments = arguments.map(|(i, value)| Argument { value, spread: rest == Some(i), ty: None });
            let Some(callee) = places.get(&holder.place()).copied() else { continue };
            let [result, thrown] = [Label::CallbackReturn(holder), Label::CallbackThrow(holder)].map(|l| nodes[&l]);
            self.within.insert(self.calls.len(), invocation);
            self.calls.push(CallOp {
                callees: vec![CalleeOp::Value(callee)],
                this: None,
                named: None,
                arguments: arguments.collect(),
                rest,
                result,
                thrown,
                join: Join::Floating,
            });
        }
    }

    /// Keeps the environment `callee` of a function that suspends as long as its state, `task`, which goes on with it.
    fn keep_environment(&mut self, callee: Option<Var>, is_generator: bool, task: Option<Var>) {
        let Some(callee) = callee else { return };
        if is_generator {
            // Whoever has the generator object may go on with the body at any time.
            self.graph().raise_all(callee, Level::Core, Reason::Native);
        } else if let Some(state) = task {
            self.graph().hold(callee, state);
        }
    }

    /// Gives the arguments of `call` to the parameters of `id`. A rest parameter holds those from its position on,
    /// unless the caller already made its array.
    fn pass(&mut self, id: FunctionId, call: &CallOp, nodes: &BTreeMap<Label, Var>) {
        let rest = rest_position(self.model, id);
        let most = self.model.functions[id].params.len().max(call.arguments.len());
        for (position, argument) in call.arguments.iter().enumerate() {
            let is_array = call.rest == Some(position);
            if is_array && rest == call.rest {
                if let Some(to) = nodes.get(&Label::Param(position)) {
                    self.graph().flow(argument.value, *to);
                }
                continue;
            }
            let last = if argument.spread { most } else { position };
            let value = if argument.spread { self.graph().content(argument.value) } else { argument.value };
            for position in position..=last {
                let packed = rest.filter(|rest| position >= *rest);
                let Some(to) = nodes.get(&Label::Param(packed.unwrap_or(position))).copied() else { continue };
                let to = if packed.is_some() { self.graph().content(to) } else { to };
                self.graph().flow(value, to);
            }
        }
    }

    /// The task of a call: it lives as long as this function's when it is waited for, and as long as the core when
    /// nothing says when it ends.
    fn task(&mut self, join: Join) -> Var {
        let task = self.graph().node();
        if join == Join::Floating {
            self.graph().raise(task, Level::Core, Reason::FloatingPromise);
        } else {
            let own = self.label(Label::Task);
            self.graph().hold(task, own);
        }
        task
    }

    fn native(&mut self, index: usize, call: &CallOp, native: Native) {
        if self.done.insert((index, Target::Unknown)) {
            self.changed = true;
            self.native_values(call, native);
            if let Some(callback) = native.callback {
                self.native_callback(call, callback);
            }
        }
        // A function given where native code is not known to call it may be called at any time.
        for (position, argument) in call.arguments.iter().enumerate() {
            let known = native.callback.is_some_and(|c| c.takes(position));
            let kept = matches!(native.arguments, Arguments::Receiver | Arguments::Result | Arguments::FirstHolds);
            let given_back = matches!(native.result, Returned::Argument | Returned::ArgumentElement);
            if !native.calls_none
                && !known
                && !kept
                && !given_back
                && !self.built.graph.targets(argument.value).is_empty()
            {
                self.changed |= self.graph().raise_all(argument.value, Level::Core, Reason::Native);
            }
        }
    }

    /// Where the arguments of native code go, and where its result comes from.
    fn native_values(&mut self, call: &CallOp, native: Native) {
        for argument in &call.arguments {
            let inside = self.graph().content(argument.value);
            let value = if argument.spread { inside } else { argument.value };
            match native.arguments {
                Arguments::Read => {}
                Arguments::Receiver => {
                    if let Some(this) = call.this {
                        let held = self.graph().content(this);
                        self.graph().flow(value, held);
                    }
                }
                Arguments::Result => {
                    let held = self.graph().content(call.result);
                    self.graph().flow(value, held);
                }
                Arguments::ResultHolds => {
                    let held = self.graph().content(call.result);
                    self.graph().flow(value, held);
                    self.graph().merge(inside, held);
                }
                Arguments::FirstHolds => {
                    let Some(first) = call.arguments.first().filter(|first| first.value != argument.value) else {
                        continue;
                    };
                    let held = self.graph().content(first.value);
                    self.graph().flow(value, held);
                    self.graph().merge(inside, held);
                }
                Arguments::Kept => {
                    self.graph().raise_all(value, Level::Core, Reason::Native);
                }
            }
        }
        if native.arguments == Arguments::Kept
            && let Some(this) = call.this
        {
            self.graph().raise_all(this, Level::Core, Reason::Native);
        }
        self.native_result(call, native.result);
    }

    fn native_result(&mut self, call: &CallOp, result: Returned) {
        let this = call.this.unwrap_or(call.result);
        match result {
            Returned::Scalar | Returned::String | Returned::Fresh => {}
            Returned::Copy => {
                let (from, to) = (self.graph().content(this), self.graph().content(call.result));
                self.graph().merge(from, to);
            }
            Returned::Made => {
                let (from, to) = (self.graph().content(this), self.graph().content(call.result));
                self.graph().merge(from, to);
                // One allocation stands for all of them.
                self.graph().flow(call.result, to);
            }
            Returned::Element => {
                let from = self.graph().content(this);
                self.graph().flow(from, call.result);
            }
            Returned::Receiver => {
                self.graph().flow(this, call.result);
            }
            Returned::ArgumentElement => {
                if let Some(argument) = call.arguments.first() {
                    let from = self.graph().content(argument.value);
                    self.graph().flow(from, call.result);
                }
            }
            Returned::Argument => {
                if let Some(argument) = call.arguments.first() {
                    self.graph().flow(argument.value, call.result);
                }
            }
            Returned::Accumulated => {
                let from = self.graph().content(this);
                self.graph().flow(from, call.result);
                if let Some(initial) = call.arguments.get(1) {
                    self.graph().flow(initial.value, call.result);
                }
            }
            Returned::Anything => self.anything(call.result, Reason::Native),
        }
    }

    /// The calls native code makes of the function it is given.
    fn native_callback(&mut self, call: &CallOp, callback: Callback) {
        let this = call.this.unwrap_or(call.result);
        let source = match callback {
            Callback::ArgumentElementToResult => call.arguments.first().map_or(this, |a| a.value),
            _ => this,
        };
        let element = self.graph().content(source);
        let held = self.graph().content(call.result);
        let index = self.graph().node();
        let (arguments, result) = match callback {
            Callback::Element => (vec![element, index, this], self.graph().node()),
            Callback::ElementToResult | Callback::ArgumentElementToResult => (vec![element, index, this], held),
            Callback::Pair => (vec![element, element], self.graph().node()),
            Callback::Accumulate => (vec![call.result, element, index, this], call.result),
            Callback::Settled => (vec![element], held),
            Callback::Executor => (self.settlers(call.result), self.graph().node()),
        };
        let floating = callback == Callback::Settled && call.join == Join::Floating;
        for (position, argument) in call.arguments.iter().enumerate().filter(|(i, _)| callback.takes(*i)) {
            if floating {
                // It runs once the promise settles, which nothing waits for.
                self.graph().raise_all(argument.value, Level::Core, Reason::FloatingPromise);
                self.graph().raise_all(this, Level::Core, Reason::FloatingPromise);
                self.anything(call.result, Reason::FloatingPromise);
                continue;
            }
            let arguments = if callback == Callback::Settled && position == 1 { Vec::new() } else { arguments.clone() };
            self.calls.push(CallOp {
                callees: vec![CalleeOp::Value(argument.value)],
                this: None,
                named: None,
                arguments: arguments.into_iter().map(|value| Argument { value, spread: false, ty: None }).collect(),
                rest: None,
                result,
                thrown: call.thrown,
                join: Join::Floating,
            });
        }
    }

    /// The two functions a promise gives its executor: both hold the promise, and what the second gets may be thrown
    /// anywhere the promise is awaited.
    fn settlers(&mut self, promise: Var) -> Vec<Var> {
        let (resolve, reject) = (self.graph().node(), self.graph().node());
        self.graph().target(resolve, Target::Settle(promise));
        self.graph().target(reject, Target::Unknown);
        self.graph().hold(promise, resolve);
        self.graph().hold(promise, reject);
        vec![resolve, reject]
    }

    /// Every value of a function that suspends lives as long as its state.
    fn suspended(&mut self) {
        let Some(frame) = self.flow.frame else { return };
        for var in 0..self.flow.vars {
            if var != frame && self.graph().find(var) != self.built.graph.find(frame) {
                self.graph().hold(var, frame);
            }
        }
    }

    /// The functions whose values reach the callers, or live as long as the core: any code may call them.
    fn leaks(&mut self) {
        let levels = self.built.graph.levels();
        let mut seen: BTreeSet<Var> = BTreeSet::new();
        for (label, var) in &self.built.labels.clone() {
            let content = self.graph().content(*var);
            seen.insert(self.graph().find(content));
            // The parameter itself is a variable of this function.
            if !matches!(label, Label::Param(_) | Label::This) {
                seen.insert(self.graph().find(*var));
            }
        }
        for op in &self.flow.ops {
            let Op::Function(var, id) = op else { continue };
            let var = self.graph().find(*var);
            let mut reached = self.built.graph.reached(var, false);
            reached[var] = true;
            let is_out = |v: usize| levels[v].0 == Level::Core || seen.contains(&v);
            if reached.iter().enumerate().any(|(v, reached)| *reached && is_out(v)) {
                self.built.leaked.insert(*id);
            }
        }
    }
}

impl Callback {
    /// Whether the argument at `position` is a function native code calls.
    fn takes(self, position: usize) -> bool {
        match self {
            Callback::ArgumentElementToResult => position == 1,
            Callback::Settled => position < 2,
            _ => position == 0,
        }
    }
}
