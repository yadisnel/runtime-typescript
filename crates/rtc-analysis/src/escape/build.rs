//! Builds the connection graph of a function from its operations and the summaries of what it calls. The calls of a
//! function value are resolved as the graph grows: a value may be a function made here, one the callers give, or one
//! nothing is known of.

mod calls;

use std::collections::{BTreeMap, BTreeSet};

use crate::escape::forms::{Form, Forms};
use crate::escape::graph::targets::Set;
use crate::escape::graph::{Graph, Holder, Label, Level, Place, Reason, Target, Var, Ways};
use crate::escape::ops::{AllocationKind, Argument, CallOp, CalleeOp, Flow, Join, Member, Op};
use crate::escape::rests::rest_position;
use crate::escape::summary::Summary;
use crate::model::{FunctionId, Model, Node};
use crate::natives::{Arguments, Callback, Calls, Native, Returned};

/// The graph of a function, with what the second phase asks of it.
#[derive(Clone, Debug, Default)]
pub struct Built {
    /// The graph.
    pub graph: Graph,
    /// The nodes its callers see.
    pub labels: BTreeMap<Label, Var>,
    /// The calls of functions of the program.
    pub invocations: Vec<Invoked>,
    /// The function values its callers give that it calls.
    pub callbacks: BTreeMap<Called, Given>,
    /// The functions that code not known may call.
    pub leaked: BTreeSet<FunctionId>,
    /// The functions that its callers may call, because its places hold them.
    pub given: BTreeSet<FunctionId>,
}

/// The function values of a place that a function calls: where they are, what runs of them and the form of the calls.
pub type Called = (Holder, Member, Form);

/// What a function gives to a function value that it calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Given {
    /// The most arguments.
    pub count: usize,
    /// The position of the array of the rest ones.
    pub rest: Option<usize>,
    /// Whether nothing waits for the promise of one of the calls.
    pub floats: bool,
    /// The positions, one for each bit, with an argument that may hold something.
    pub whole: u64,
    /// Whether the result of one of the calls is read.
    pub is_read: bool,
}

impl Given {
    /// The bit of `position`: the last one is of all that come after it too.
    fn bit(position: usize) -> u64 {
        1 << position.min(u64::BITS as usize - 1)
    }

    /// Whether every argument at `position` holds nothing: a text, a number or `undefined`.
    fn is_bare(self, position: usize) -> bool {
        self.whole & Self::bit(position) == 0
    }
}

/// A call of a function of the program, for the second phase.
#[derive(Clone, Debug)]
pub struct Invoked {
    /// The function.
    pub function: FunctionId,
    /// The node of each of its places in the graph of who calls it.
    pub places: BTreeMap<Place, Var>,
    /// The call in the source, when this is only that one and it names the function.
    pub node: Option<Node>,
}

/// A call of a function of the program, with the node of each of its labels.
struct Invocation {
    id: FunctionId,
    nodes: BTreeMap<Label, Var>,
    /// The invocation of a call of the function of the graph that this one is inside of, by index: itself for one of
    /// them.
    root: usize,
    /// How long its promise is waited for.
    join: Join,
    /// The node of what its function value holds, for a function that another one made.
    environment: Option<Var>,
}

/// The most functions of others that a call of a value follows. Each one brings its summary to the graph of who calls
/// it, and their number there grows with each level of calls. With more, the call is one of a function not known, which
/// asks for as much as any of them or for more.
pub const MAX_FUNCTIONS_FOLLOWED: usize = 8;

/// How many times more a call of a function that the server calls with a request follows. What it runs is what an
/// answer is made of, such as each component of a page, and the graph of no other function grows with it.
pub const TIMES_FOR_REQUESTS: usize = 2;

/// How the calls of the values of a program are followed.
#[derive(Clone, Debug)]
pub struct Following {
    /// The functions that only the server calls.
    pub served: BTreeSet<FunctionId>,
    /// The functions that each call of a value never runs.
    pub forms: Forms,
    /// The most functions of others that one call follows.
    pub most: usize,
    /// The functions that the server calls with a request.
    pub roots: BTreeSet<FunctionId>,
}

impl Following {
    /// The most functions of others that one call of the function `id` follows.
    fn most_of(&self, id: FunctionId) -> usize {
        if self.roots.contains(&id) { self.most.saturating_mul(TIMES_FOR_REQUESTS) } else { self.most }
    }
}

/// The summary of each function.
pub type Summaries<'s> = dyn Fn(FunctionId) -> &'s Summary + 's;

struct Builder<'m, 'p> {
    model: &'m Model<'p>,
    flow: &'m Flow,
    summaries: &'m Summaries<'m>,
    following: &'m Following,
    /// The most functions of others that one call follows here.
    most: usize,
    built: Built,
    calls: Vec<CallOp>,
    /// The invocation whose callee makes a call, by index, for those the function does not make itself.
    within: BTreeMap<usize, usize>,
    invocations: Vec<Invocation>,
    /// The first invocation of each function under each call of the function of the graph: one for the calls that
    /// something waits for and another for the rest, whose tasks do not live as long.
    under: BTreeMap<(usize, FunctionId, bool), usize>,
    /// The invocation of each function that another one made, by index: one for all its calls, or a function that gets
    /// many of them would have one for each order in which they may call each other.
    made: BTreeMap<(FunctionId, bool), usize>,
    /// The functions made here whose value holds what they capture.
    bound: BTreeSet<FunctionId>,
    /// What each call already runs.
    done: BTreeSet<(usize, Target)>,
    /// What each value that is called was the last time that its call was read, by the index of the call, and how many
    /// functions of others the call follows. None when they are too many: they may only be more.
    called: BTreeMap<(usize, Var), Option<(Set, usize)>>,
    /// What [`Self::known`] was the last time that each call was read, by its index.
    read: Vec<usize>,
    changed: bool,
}

/// The graph of the function `id`, whose operations are `flow`.
pub fn build<'m>(
    model: &'m Model<'_>,
    (id, flow): (FunctionId, &'m Flow),
    summaries: &'m Summaries<'m>,
    following: &'m Following,
) -> Built {
    let mut builder = Builder {
        model,
        flow,
        summaries,
        following,
        most: following.most_of(id),
        built: Built::default(),
        calls: Vec::new(),
        within: BTreeMap::new(),
        invocations: Vec::new(),
        under: BTreeMap::new(),
        made: BTreeMap::new(),
        bound: BTreeSet::new(),
        done: BTreeSet::new(),
        called: BTreeMap::new(),
        read: Vec::new(),
        changed: true,
    };
    builder.nodes();
    builder.operations();
    while std::mem::take(&mut builder.changed) {
        builder.built.graph.spread_targets();
        let mut index = 0;
        while index < builder.calls.len() {
            if builder.is_unread(index) {
                let call = builder.calls[index].clone();
                builder.call(index, &call);
            }
            index += 1;
        }
        if !builder.changed {
            builder.bind_given();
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

    /// Makes the nodes of the operations, with what is known of each one before anything flows to it.
    fn nodes(&mut self) {
        let flow = self.flow;
        for _ in 0..flow.vars {
            self.built.graph.node();
        }
        for (label, var) in &flow.labels {
            self.add_label(*label, *var);
        }
        for op in &flow.ops {
            match op {
                Op::Bare(var) => self.built.graph.set_bare(*var),
                Op::Unused(var) => self.built.graph.set_unused(*var),
                _ => {}
            }
        }
        for site in flow.sites.iter().filter(|site| site.kind == AllocationKind::Native) {
            self.built.graph.set_native(site.var);
        }
    }

    fn add_label(&mut self, label: Label, var: Var) {
        self.built.labels.insert(label, var);
        let content = self.graph().content(var);
        for (node, content) in [(var, false), (content, true)] {
            let place = Place { label, content };
            if place.holder().is_some() {
                self.graph().target(node, Target::Interface(place));
            }
        }
        if let Some(first) = label.first() {
            let first = self.label(first);
            self.graph().flow(var, first);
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
                Op::Bare(_) | Op::Unused(_) => {}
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

    /// Whether the call `index` may do something that it has not done yet.
    fn is_unread(&mut self, index: usize) -> bool {
        self.read.resize(self.calls.len(), 0);
        let known = self.known(&self.calls[index]);
        let is_native = self.calls[index].callees.iter().any(|callee| matches!(callee, CalleeOp::Native(_)));
        std::mem::replace(&mut self.read[index], known) != known || is_native
    }

    /// How many functions the values that `call` calls may be, which only grow, and one more.
    fn known(&self, call: &CallOp) -> usize {
        let values = call.callees.iter().filter_map(|callee| match callee {
            CalleeOp::Value(var) => Some(self.built.graph.count_targets(*var)),
            _ => None,
        });
        1 + values.sum::<usize>()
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
                    let called = self.called.entry((index, *var)).or_insert_with(|| Some(Default::default()));
                    let Some((mut read, followed)) = called.take() else { continue };
                    let targets = self.built.graph.targets_besides(*var, &mut read);
                    let is_followed = |target: &&Target| matches!(target, Target::Made(_));
                    let followed = followed + targets.iter().filter(is_followed).count();
                    if followed > self.most {
                        self.run(index, call, Some(*var), Target::Unknown);
                        continue;
                    }
                    self.called.insert((index, *var), Some((read, followed)));
                    for target in targets {
                        // The server names the function that only it calls, so no call of a value runs that one.
                        let served = &self.following.served;
                        let is_served =
                            matches!(target, Target::Function(id) | Target::Made(id) if served.contains(&id));
                        if !is_served {
                            self.run(index, call, Some(*var), target);
                        }
                    }
                }
                CalleeOp::Native(native) => self.native(index, call, *native),
            }
        }
    }

    /// Runs `target`, a function that the value `callee` may be.
    fn run(&mut self, index: usize, call: &CallOp, callee: Option<Var>, target: Target) {
        if !self.is_run(call, target) || !self.done.insert((index, target)) {
            return;
        }
        self.changed = true;
        match target {
            Target::Function(id) | Target::Made(id) if call.join == Join::Never => {
                let call = CallOp { join: self.join_inside(id), ..call.clone() };
                self.run_function(index, &call, callee, target, id);
            }
            Target::Function(id) | Target::Made(id) => self.run_function(index, call, callee, target, id),
            Target::Settle(promise) => {
                for argument in &call.arguments {
                    let held = self.graph().content(promise);
                    self.graph().flow(argument.value, held);
                }
            }
            Target::Interface(place) => match place.holder() {
                Some(holder) => self.callback(holder, call, callee),
                None => self.unknown(call, callee),
            },
            Target::Settler => self.unknown(call, None),
            Target::Unknown => self.unknown(call, callee),
        }
    }

    /// Runs function `id`, which `target` says.
    fn run_function(&mut self, index: usize, call: &CallOp, callee: Option<Var>, target: Target, id: FunctionId) {
        if matches!(target, Target::Made(_)) {
            return self.run_made(id, call, callee);
        }
        match self.running(index, id, call.join) {
            Some(invocation) => self.run_again(invocation, call, callee),
            None => self.invoke(index, id, call, callee),
        }
    }

    /// How the promises that function `id` waits for end when its own value is no promise. The body of an async
    /// generator goes on when its caller asks, so nothing says when; any other function has no `await`.
    fn join_inside(&self, id: FunctionId) -> Join {
        let info = &self.model.functions[id];
        if info.is_async && info.is_generator { Join::Floating } else { Join::Awaited }
    }

    /// Whether what `call` runs may be `target`: it is a member of the kind that the call asks for, and no `async`
    /// function when the value of the call cannot be a promise.
    fn is_run(&self, call: &CallOp, target: Target) -> bool {
        let member = call.member;
        match target {
            Target::Function(id) | Target::Made(id) => {
                let info = &self.model.functions[id];
                let is_promise = info.is_async && !info.is_generator;
                let may_run = self.following.forms.may_run(call.form, id);
                member.admits(info.kind) && !(is_promise && call.join == Join::Never) && may_run
            }
            Target::Settle(_) | Target::Settler => !matches!(member, Member::Getter | Member::Setter),
            Target::Interface(_) | Target::Unknown => true,
        }
    }

    /// A call of a function nothing is known of: it may keep what it gets and return what lives as long as the core,
    /// what it captures among it.
    fn unknown(&mut self, call: &CallOp, callee: Option<Var>) {
        for argument in call.arguments.iter().map(|a| a.value).chain(call.this) {
            self.graph().raise_all(argument, Level::Core, Reason::UnknownCall);
        }
        if let Some(callee) = callee {
            // Something else holds the function: the reason of that, when it is known, comes before this one.
            self.graph().raise_all(callee, Level::Core, Reason::ModuleBinding);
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
    fn callback(&mut self, holder: Holder, call: &CallOp, callee: Option<Var>) {
        let member = match call.member {
            Member::Value if call.join == Join::Never => Member::Settled,
            member => member,
        };
        if self.built.callbacks.get(&(holder, member, call.form)).is_some_and(|given| given.rest != call.rest) {
            // It is called as functions of two types, so its callers do not know what a position is.
            return self.unknown(call, callee);
        }
        let mut whole = 0;
        for (position, argument) in call.arguments.iter().enumerate() {
            if !self.built.graph.is_bare(argument.value) {
                whole |= Given::bit(position);
            }
            let to = self.label(Label::CallbackArgument(holder, call.form, position));
            self.graph().flow(argument.value, to);
        }
        let (floats, is_read) = (call.join == Join::Floating, !self.built.graph.is_unused(call.result));
        let given = self.built.callbacks.entry((holder, member, call.form)).or_default();
        *given = Given {
            count: given.count.max(call.arguments.len()),
            rest: call.rest,
            floats: given.floats || floats,
            whole: given.whole | whole,
            is_read: given.is_read || is_read,
        };
        let results = [Label::CallbackReturn(holder, call.form), Label::CallbackThrow(holder, call.form)];
        for (label, into) in results.into_iter().zip([call.result, call.thrown]) {
            let given = self.label(label);
            self.graph().flow(given, into);
        }
    }

    /// Says of the nodes of the calls of `form` of `holder` what every one of them says: which arguments hold nothing,
    /// and that the result is not read. All of them have the same nodes.
    fn given_nodes(
        &mut self,
        (holder, form): (Holder, Form),
        callbacks: &[(Called, Given)],
        nodes: &BTreeMap<Label, Var>,
    ) {
        let mut all = Given::default();
        for (_, given) in callbacks.iter().filter(|((other, _, of), _)| (*other, *of) == (holder, form)) {
            all.count = all.count.max(given.count);
            all.whole |= given.whole;
            all.is_read |= given.is_read;
        }
        for position in (0..all.count).filter(|position| all.is_bare(*position)) {
            if let Some(argument) = nodes.get(&Label::CallbackArgument(holder, form, position)) {
                self.graph().set_bare(*argument);
            }
        }
        if !all.is_read
            && let Some(result) = nodes.get(&Label::CallbackReturn(holder, form))
        {
            self.graph().set_unused(*result);
        }
    }

    /// The calls that an invocation makes of the functions its caller gives.
    fn given_calls(
        &mut self,
        invocation: usize,
        callbacks: &[(Called, Given)],
        nodes: &BTreeMap<Label, Var>,
        places: &BTreeMap<Place, Var>,
    ) {
        for (holder, _, form) in callbacks.iter().map(|(key, _)| *key) {
            self.given_nodes((holder, form), callbacks, nodes);
        }
        for ((holder, member, form), Given { count, rest, floats, .. }) in callbacks.iter().copied() {
            let join = match member {
                Member::Settled => Join::Never,
                _ if floats => Join::Floating,
                _ => self.invocations[invocation].join,
            };
            let argument = |i| nodes.get(&Label::CallbackArgument(holder, form, i)).copied();
            let arguments = (0..count).filter_map(argument).enumerate();
            let arguments = arguments.map(|(i, value)| Argument { value, spread: rest == Some(i), ty: None });
            let callees = holder.places().into_iter().filter_map(|place| places.get(&place));
            let callees: Vec<CalleeOp> = callees.map(|callee| CalleeOp::Value(*callee)).collect();
            let [result, thrown] =
                [Label::CallbackReturn(holder, form), Label::CallbackThrow(holder, form)].map(|l| nodes[&l]);
            self.within.insert(self.calls.len(), invocation);
            self.calls.push(CallOp {
                callees,
                this: None,
                named: None,
                arguments: arguments.collect(),
                rest,
                result,
                thrown,
                join,
                member,
                form,
                node: None,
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
            if native.calls != Calls::Nothing
                && !known
                && !kept
                && !given_back
                && self.built.graph.count_targets(argument.value) > 0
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
                member: Member::Value,
                form: Form::Any,
                node: None,
            });
        }
    }

    /// The two functions a promise gives its executor: both hold the promise, and what the second gets may be thrown
    /// anywhere the promise is awaited.
    fn settlers(&mut self, promise: Var) -> Vec<Var> {
        let (resolve, reject) = (self.graph().node(), self.graph().node());
        self.graph().target(resolve, Target::Settle(promise));
        self.graph().target(reject, Target::Settler);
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

    /// The nodes whose values the callers see.
    fn visible(&mut self) -> BTreeSet<Var> {
        let mut seen = BTreeSet::new();
        for (label, var) in self.built.labels.clone() {
            for content in [false, true] {
                if !(Place { label, content }).is_own() {
                    let node = if content { self.graph().content(var) } else { var };
                    seen.insert(self.graph().find(node));
                }
            }
        }
        seen
    }

    /// Makes what each function made here captures a part of what its value holds, when that value reaches the callers:
    /// they run it without the variables of this function.
    fn bind_given(&mut self) {
        let seen = self.visible();
        for op in &self.flow.ops {
            let Op::Function(var, id) = op else { continue };
            if self.bound.contains(id) {
                continue;
            }
            let var = self.graph().find(*var);
            let reached = self.built.graph.reached(var, Ways::Flows);
            if seen.contains(&var) || seen.iter().any(|node| reached[*node]) {
                self.bound.insert(*id);
                self.bind(var);
            }
        }
    }

    fn bind(&mut self, function: Var) {
        self.changed = true;
        let environment = self.graph().content(function);
        for op in &self.flow.ops {
            let Op::Hold(held, holder) = op else { continue };
            if self.graph().find(*holder) != function {
                continue;
            }
            self.graph().flow(*held, environment);
            if self.is_assigned(*held) {
                // The function may be what assigns it.
                self.graph().flow(environment, *held);
            }
        }
    }

    /// Whether `var` is the node of a variable that is assigned after its declaration.
    fn is_assigned(&self, var: Var) -> bool {
        let captured = self.built.labels.iter().filter_map(|(label, var)| match label {
            Label::Captured(symbol) => Some((symbol, var)),
            _ => None,
        });
        let mut variables = self.flow.variables.iter().chain(captured);
        variables.any(|(symbol, of)| *of == var && self.model.assigned.contains(symbol))
    }

    /// The functions that live as long as the core, which any code may call, and those that the callers get.
    fn leaks(&mut self) {
        let levels = self.built.graph.levels();
        let seen = self.visible();
        for (var, id) in self.built.graph.functions() {
            if levels[var].all.0 == Level::Core {
                self.built.leaked.insert(id);
            }
            if seen.contains(&var) {
                self.built.given.insert(id);
            }
        }
    }
}
