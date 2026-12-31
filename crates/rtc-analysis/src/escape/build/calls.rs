//! The calls of the functions of the program: the summary of each one goes into the graph of who calls it.

use std::collections::BTreeMap;

use crate::escape::build::{Builder, Invocation, Invoked};
use crate::escape::graph::{Label, Place, Var};
use crate::escape::ops::{CallOp, Join};
use crate::model::{FunctionId, FunctionKind};

impl Builder<'_, '_> {
    /// The invocation of function `id` under the same call of the function of the graph as the call `index`, which is
    /// inside an invocation.
    pub(super) fn running(&self, index: usize, id: FunctionId, join: Join) -> Option<usize> {
        let root = self.invocations[*self.within.get(&index)?].root;
        self.under.get(&(root, id, join == Join::Floating)).copied()
    }

    /// One more call of a function under one call of the function of the graph: it has the nodes of the first, so that
    /// a function that calls itself through its arguments has an end, and functions that take functions are not
    /// followed along every path between them, whose number grows with the power of their depth.
    pub(super) fn run_again(&mut self, invocation: usize, call: &CallOp, callee: Option<Var>) {
        let (id, nodes) = (self.invocations[invocation].id, self.invocations[invocation].nodes.clone());
        self.built.invocations[invocation].node = None;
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
    pub(super) fn invoke(&mut self, index: usize, id: FunctionId, call: &CallOp, callee: Option<Var>) {
        let summary = (self.summaries)(id);
        let info = &self.model.functions[id];
        let mut nodes: BTreeMap<Label, Var> = BTreeMap::new();
        for label in summary.labels() {
            let node = match label {
                Label::This if info.kind == FunctionKind::Arrow => self.label(Label::This),
                Label::This => call.this.unwrap_or_else(|| self.graph().node()),
                Label::Captured(_) => self.outer(label),
                Label::Return if self.graph().is_unused(call.result) => {
                    let result = self.graph().node();
                    self.graph().hold(result, call.result);
                    result
                }
                Label::Return => call.result,
                Label::Throw => call.thrown,
                Label::Task => self.task(call.join),
                Label::Param(_)
                | Label::CallbackArgument(..)
                | Label::CallbackReturn(..)
                | Label::CallbackThrow(..) => self.graph().node(),
            };
            nodes.insert(label, node);
        }
        self.keep_environment(callee, info.is_generator, nodes.get(&Label::Task).copied());
        self.pass(id, call, &nodes);
        let own = self.invocations.len();
        let root = self.within.get(&index).map_or(own, |within| self.invocations[*within].root);
        let at = self.begin(Invocation { id, nodes, root, join: call.join, environment: None });
        self.built.invocations[at].node = call.node;
    }

    /// Adds what `invocation` does; its index.
    fn begin(&mut self, invocation: Invocation) -> usize {
        let id = invocation.id;
        let mut places = BTreeMap::new();
        for (label, node) in &invocation.nodes {
            places.insert(Place { label: *label, content: false }, *node);
            places.insert(Place { label: *label, content: true }, self.graph().content(*node));
        }
        let summary = (self.summaries)(id);
        summary.apply(self.graph(), &places);
        let at = self.invocations.len();
        let nodes = invocation.nodes.clone();
        if invocation.environment.is_none() {
            self.under.insert((invocation.root, id, invocation.join == Join::Floating), at);
        }
        self.invocations.push(invocation);
        self.given_calls(at, &summary.callbacks(), &nodes, &places);
        self.built.invocations.push(Invoked { function: id, places, node: None });
        at
    }

    /// A call of function `id`, which another one made, through its value `callee`.
    pub(super) fn run_made(&mut self, id: FunctionId, call: &CallOp, callee: Option<Var>) {
        let at = match self.made.get(&(id, call.join == Join::Floating)) {
            Some(at) => *at,
            None => self.begin_made(id, call.join),
        };
        let (nodes, environment) = (self.invocations[at].nodes.clone(), self.invocations[at].environment);
        if let (Some(callee), Some(environment)) = (callee, environment) {
            let held = self.graph().content(callee);
            self.graph().merge(held, environment);
        }
        let info = &self.model.functions[id];
        if let (Some(this), Some(to)) = (call.this, nodes.get(&Label::This))
            && info.kind != FunctionKind::Arrow
        {
            self.graph().flow(this, *to);
        }
        self.pass(id, call, &nodes);
        for (label, into) in [(Label::Return, call.result), (Label::Throw, call.thrown)] {
            if let Some(from) = nodes.get(&label) {
                self.graph().flow(*from, into);
            }
        }
        let state = nodes.get(&Label::Task).copied();
        if let Some(state) = state {
            let task = self.task(call.join);
            self.graph().hold(state, task);
        }
        self.keep_environment(callee, info.is_generator, state);
    }

    /// The invocation of function `id`, which another one made, with nodes that belong to none of its calls.
    fn begin_made(&mut self, id: FunctionId, join: Join) -> usize {
        let value = self.graph().node();
        let environment = self.graph().content(value);
        let is_arrow = self.model.functions[id].kind == FunctionKind::Arrow;
        let mut nodes = BTreeMap::new();
        for label in (self.summaries)(id).labels() {
            let is_held = matches!(label, Label::Captured(_)) || label == Label::This && is_arrow;
            nodes.insert(label, if is_held { environment } else { self.graph().node() });
        }
        let root = self.invocations.len();
        let at = self.begin(Invocation { id, nodes, root, join, environment: Some(environment) });
        self.made.insert((id, join == Join::Floating), at);
        at
    }
}
