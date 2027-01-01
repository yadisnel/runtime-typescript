//! The connection graph of one function. A node stands for a variable, the result of an expression
//! or what an object holds; its level is how long the values in it must live. A flow `a -> b` makes the values of
//! `a` live as long as `b` asks, and since both may then name one object, what they hold is one node.

pub mod targets;

use std::collections::BTreeSet;

use rtc_types::ir::SymbolId;

use crate::escape::forms::Form;
use crate::escape::graph::targets::{Numbered, Set};
use crate::escape::settled::Settled;
use crate::model::FunctionId;

/// A node of a [`Graph`].
pub type Var = usize;

/// How long a value must live.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// As long as its function runs.
    #[default]
    Frame,
    /// As long as the request.
    Request,
    /// Longer than any request.
    Core,
}

/// Why a value must live as long as it does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// Nothing outside its function holds it.
    #[default]
    Local,
    /// An object or a closure of its function holds it, or its function throws it.
    Stored,
    /// The caller of its function may hold it.
    Caller,
    /// Its size is known only when it is made, or a loop makes it more than once.
    Size,
    /// A module binding, or an object one holds, holds it.
    ModuleBinding,
    /// It is passed to native code that may keep it.
    Native,
    /// It is passed to a function that is not known.
    UnknownCall,
    /// It is given to, or returned by, a function that code not known calls.
    UnknownCaller,
    /// A promise nothing awaits holds it.
    FloatingPromise,
    /// Its function runs outside requests only, where there is no arena.
    OutsideRequest,
}

/// How long the values of a node must live, with the reason. A node has values of any kind, and what asks for a text
/// says nothing of the objects that are beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Life {
    /// All of them.
    pub all: (Level, Reason),
    /// Those that hold nothing, a text or a number: never less than the rest.
    pub bare: (Level, Reason),
}

impl Life {
    /// The same for every value.
    #[must_use]
    pub fn of_all(level: Level, reason: Reason) -> Self {
        Self { all: (level, reason), bare: (level, reason) }
    }

    /// What it asks of the values that hold nothing, and nothing of the others.
    #[must_use]
    pub fn of_bare(self) -> Self {
        Self { all: Default::default(), bare: self.bare }
    }

    /// The longer of the two for each kind of value.
    #[must_use]
    pub fn longer(self, other: Self) -> Self {
        Self { all: higher(self.all, other.all), bare: higher(self.bare, other.bare) }
    }

    /// The same for every value, when those that hold nothing are in the same place as the rest.
    #[must_use]
    pub fn together(self) -> Self {
        Self { all: higher(self.all, self.bare), ..self }
    }

    /// What it asks for longer than a request: nothing of the values that it does not ask it of.
    pub fn of_core(self) -> Option<Self> {
        match (self.all.0, self.bare.0) {
            (Level::Core, _) => Some(self),
            (_, Level::Core) => Some(self.of_bare()),
            _ => None,
        }
    }
}

/// The ways from a value to what holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ways {
    /// The flows.
    Flows,
    /// The flows and what holds a value otherwise.
    Held,
    /// The same without those that only a value that holds nothing goes.
    HeldWhole,
}

/// What a value that is called may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// A function that this one makes: what it captures are variables of this one, or that this one captures too.
    Function(FunctionId),
    /// A function that another one made: what it captures is among what its value holds.
    Made(FunctionId),
    /// The function value the interface node of this index holds.
    Interface(Place),
    /// The function that settles the promise in a node.
    Settle(Var),
    /// A function that settles a promise that is not known: it keeps what it gets, and gives nothing.
    Settler,
    /// Any function.
    Unknown,
}

/// A node of a function that its callers see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Label {
    /// The receiver.
    This,
    /// A parameter, by position.
    Param(usize),
    /// A variable of a function around it.
    Captured(SymbolId),
    /// The result.
    Return,
    /// What it throws.
    Throw,
    /// The task it runs in: how long the `async` functions it starts may run.
    Task,
    /// An argument, by position, of the calls it makes to a function value its callers give.
    CallbackArgument(Holder, Form, usize),
    /// The result of those calls.
    CallbackReturn(Holder, Form),
    /// What it throws.
    CallbackThrow(Holder, Form),
}

/// Where a function value its callers give is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Holder {
    /// The receiver, or what it holds.
    This(bool),
    /// A parameter, or what it holds.
    Param(usize, bool),
    /// A captured variable, or what it holds.
    Captured(SymbolId, bool),
    /// What the function value of one of those gives, or what that holds. What the calls of a function found so give is
    /// here too: a function has a known number of holders.
    Given(Source),
    /// The same for what they throw.
    Thrown(Source),
}

/// A [`Holder`] that is not the result of another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// The receiver, or what it holds.
    This(bool),
    /// A parameter, or what it holds.
    Param(usize, bool),
    /// A captured variable, or what it holds.
    Captured(SymbolId, bool),
}

impl Source {
    fn holder(self) -> Holder {
        match self {
            Source::This(content) => Holder::This(content),
            Source::Param(i, content) => Holder::Param(i, content),
            Source::Captured(s, content) => Holder::Captured(s, content),
        }
    }
}

/// A label's node, or the node of what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    /// The label.
    pub label: Label,
    /// Whether it is what the label's value holds.
    pub content: bool,
}

impl Label {
    /// The label whose holder stands for the functions of this one: what the calls of a function that another one gave
    /// give or throw is among what the calls of the first give or throw, and so is that of the calls of each form.
    pub fn first(self) -> Option<Self> {
        let first = match self {
            Label::CallbackReturn(holder, _) => Label::CallbackReturn(holder.source().holder(), Form::Usual),
            Label::CallbackThrow(holder, _) => Label::CallbackThrow(holder.source().holder(), Form::Usual),
            _ => return None,
        };
        (first != self).then_some(first)
    }
}

impl Place {
    /// Whether it is a variable of the function itself: its callers see only what its value holds.
    pub fn is_own(self) -> bool {
        !self.content && matches!(self.label, Label::Param(_) | Label::This)
    }

    /// Where a function value read from this place is, when calls to it are left to the callers.
    pub fn holder(self) -> Option<Holder> {
        match self.label {
            Label::This => Some(Holder::This(self.content)),
            Label::Param(i) => Some(Holder::Param(i, self.content)),
            Label::Captured(s) => Some(Holder::Captured(s, self.content)),
            Label::CallbackReturn(holder, _) => Some(Holder::Given(holder.source())),
            Label::CallbackThrow(holder, _) => Some(Holder::Thrown(holder.source())),
            _ => None,
        }
    }
}

impl Holder {
    /// Its places.
    pub fn places(self) -> Vec<Place> {
        let both = |label| [false, true].map(|content| Place { label, content }).to_vec();
        match self {
            Holder::This(content) => vec![Place { label: Label::This, content }],
            Holder::Param(i, content) => vec![Place { label: Label::Param(i), content }],
            Holder::Captured(s, content) => vec![Place { label: Label::Captured(s), content }],
            Holder::Given(source) => both(Label::CallbackReturn(source.holder(), Form::Usual)),
            Holder::Thrown(source) => both(Label::CallbackThrow(source.holder(), Form::Usual)),
        }
    }

    /// The place of the first function of the calls that lead to it.
    pub fn first_place(self) -> Place {
        let (label, content) = match self.source() {
            Source::This(content) => (Label::This, content),
            Source::Param(i, content) => (Label::Param(i), content),
            Source::Captured(s, content) => (Label::Captured(s), content),
        };
        Place { label, content }
    }

    /// Where the first function of the calls that lead to it is.
    fn source(self) -> Source {
        match self {
            Holder::This(content) => Source::This(content),
            Holder::Param(i, content) => Source::Param(i, content),
            Holder::Captured(s, content) => Source::Captured(s, content),
            Holder::Given(source) | Holder::Thrown(source) => source,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct NodeData {
    floor: Life,
    /// Where its values go.
    flows: BTreeSet<Var>,
    /// What holds its values without being an alias of them: a closure for a variable it captures.
    held_by: BTreeSet<Var>,
    /// The node of what its values hold; its own for a node of that kind.
    content: Option<Var>,
    /// The nodes whose values hold this one's.
    holders: BTreeSet<Var>,
    /// Whether its values hold nothing.
    is_bare: bool,
    /// Whether no code reads its values.
    is_unused: bool,
    /// Whether native code makes its value, with the texts that it holds in the same place.
    is_native: bool,
    /// What its value may be when it is called.
    targets: Set,
}

/// The graph.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    nodes: Vec<NodeData>,
    /// The node each one was merged into.
    parents: Vec<Var>,
    /// What the targets of the nodes stand for.
    numbered: Numbered,
    /// The nodes that have targets, or flows, which they did not say to the ones after them.
    unspread: BTreeSet<Var>,
}

impl Graph {
    /// A new node.
    pub fn node(&mut self) -> Var {
        self.nodes.push(NodeData::default());
        self.parents.push(self.nodes.len() - 1);
        self.nodes.len() - 1
    }

    /// How many nodes it has, the ones merged into others included.
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// How long the values of each node must live whatever holds them.
    pub(super) fn floors(&self) -> Vec<Life> {
        self.nodes.iter().map(|node| node.floor).collect()
    }

    /// Whether native code makes the value of `var`, with the texts in it.
    pub(super) fn is_native(&self, var: Var) -> bool {
        self.nodes[var].is_native
    }

    /// The node of what the values of `var` hold, if it has one.
    pub(super) fn known_content(&self, var: Var) -> Option<Var> {
        self.nodes[self.find(var)].content.map(|content| self.find(content))
    }

    /// The node `var` is now.
    pub fn find(&self, var: Var) -> Var {
        let mut current = var;
        while self.parents[current] != current {
            current = self.parents[current];
        }
        current
    }

    /// The node of what the values of `var` hold.
    pub fn content(&mut self, var: Var) -> Var {
        let var = self.find(var);
        if let Some(content) = self.nodes[var].content {
            return self.find(content);
        }
        let content = self.node();
        self.nodes[content].content = Some(content);
        self.nodes[content].holders.insert(var);
        self.nodes[var].content = Some(content);
        content
    }

    /// Says that the values of `var` hold nothing, before anything flows to it or from it.
    pub fn set_bare(&mut self, var: Var) {
        let var = self.find(var);
        self.nodes[var].is_bare = true;
    }

    /// Whether the values of `var` hold nothing.
    pub fn is_bare(&self, var: Var) -> bool {
        self.nodes[self.find(var)].is_bare
    }

    /// Says that no code reads the values of `var`, before anything flows to it: what goes there lives as long as it
    /// asks and shares nothing with what else goes.
    pub fn set_unused(&mut self, var: Var) {
        let var = self.find(var);
        self.nodes[var].is_unused = true;
    }

    /// Whether no code reads the values of `var`.
    pub fn is_unused(&self, var: Var) -> bool {
        self.nodes[self.find(var)].is_unused
    }

    /// Says that native code makes the value of `var`.
    pub fn set_native(&mut self, var: Var) {
        let var = self.find(var);
        self.nodes[var].is_native = true;
    }

    /// Adds the flow `from -> to`; whether the graph changed.
    pub fn flow(&mut self, from: Var, to: Var) -> bool {
        let (from, to) = (self.find(from), self.find(to));
        if self.nodes[to].is_unused {
            return self.hold(from, to);
        }
        if from == to || !self.nodes[from].flows.insert(to) {
            return false;
        }
        if !self.nodes[from].targets.is_empty() {
            self.unspread.insert(from);
        }
        if self.nodes[from].is_bare || self.nodes[to].is_bare {
            return true;
        }
        let (a, b) = (self.content(from), self.content(to));
        self.merge(a, b);
        true
    }

    /// Adds the flow `from -> to` of values that hold nothing; whether the graph changed.
    pub fn flow_bare(&mut self, from: Var, to: Var) -> bool {
        let through = self.node();
        self.set_bare(through);
        self.flow(from, through) | self.flow(through, to)
    }

    /// Makes the values of `held` live as long as those of `holder`; whether the graph changed.
    pub fn hold(&mut self, held: Var, holder: Var) -> bool {
        let (held, holder) = (self.find(held), self.find(holder));
        held != holder && self.nodes[held].held_by.insert(holder)
    }

    /// Makes the values of `held` that hold nothing live as long as those of `holder`; whether the graph changed.
    pub fn hold_bare(&mut self, held: Var, holder: Var) -> bool {
        let through = self.node();
        self.set_bare(through);
        self.flow(held, through) | self.hold(through, holder)
    }

    /// Makes two nodes of what objects hold one; whether the graph changed.
    pub fn merge(&mut self, a: Var, b: Var) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        let (into, from) = (a.min(b), a.max(b));
        self.parents[from] = into;
        let data = std::mem::take(&mut self.nodes[from]);
        let node = &mut self.nodes[into];
        node.floor = node.floor.longer(data.floor);
        node.flows.extend(data.flows);
        node.held_by.extend(data.held_by);
        node.holders.extend(data.holders);
        node.is_bare &= data.is_bare;
        node.is_unused &= data.is_unused;
        node.is_native |= data.is_native;
        node.targets.join(&data.targets);
        self.unspread.insert(into);
        true
    }

    /// Makes the values of `var` live at least as long as `level`; whether the graph changed.
    pub fn raise(&mut self, var: Var, level: Level, reason: Reason) -> bool {
        self.raise_to(var, Life::of_all(level, reason))
    }

    /// Makes the values of `var` live at least as long as `life`; whether the graph changed.
    pub fn raise_to(&mut self, var: Var, life: Life) -> bool {
        let var = self.find(var);
        let floor = self.nodes[var].floor.longer(life);
        std::mem::replace(&mut self.nodes[var].floor, floor) != floor
    }

    /// Raises `var` and what it holds.
    pub fn raise_all(&mut self, var: Var, level: Level, reason: Reason) -> bool {
        let content = self.content(var);
        self.raise(var, level, reason) | self.raise(content, level, reason)
    }

    /// How long the values of every node must live: the longest floor among the nodes that hold them. A node whose
    /// values hold nothing asks nothing of the other values of the ones that flow to it.
    pub fn levels(&self) -> Vec<Life> {
        Settled::new(self).lives([])
    }

    fn roots(&self) -> impl Iterator<Item = Var> + '_ {
        (0..self.nodes.len()).filter(|v| self.parents[*v] == *v)
    }

    /// The nodes that ask the values of `var` to live as long as theirs, along `ways`.
    pub(super) fn outward(&self, var: Var, ways: Ways) -> impl Iterator<Item = Var> + '_ {
        let node = &self.nodes[var];
        let flows = node.flows.iter().map(|v| self.find(*v));
        let flows = flows.filter(move |v| ways != Ways::HeldWhole || !self.nodes[*v].is_bare);
        let other = node.held_by.iter().chain(&node.holders).filter(move |_| ways != Ways::Flows);
        flows.chain(other.map(|v| self.find(*v)))
    }

    /// The nodes that ask the values of `var` to live as long as theirs, each with whether it asks that only of those
    /// that hold nothing.
    pub(super) fn asking(&self, var: Var) -> impl Iterator<Item = (Var, bool)> + '_ {
        let node = &self.nodes[var];
        let flows = node.flows.iter().map(|v| self.find(*v)).map(|v| (v, self.nodes[v].is_bare));
        flows.chain(node.held_by.iter().chain(&node.holders).map(|v| (self.find(*v), false)))
    }

    /// Whether an object or a closure may hold the values of `var`. A result that no code reads holds none of them: it
    /// is one more name for them.
    pub fn is_held(&self, var: Var) -> bool {
        let start = self.find(var);
        let mut seen = BTreeSet::from([start]);
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            let node = &self.nodes[current];
            let is_content = node.content.map(|content| self.find(content)) == Some(current);
            let mut holders = node.held_by.iter().map(|holder| self.find(*holder));
            if is_content || holders.any(|holder| !self.nodes[holder].is_unused) {
                return true;
            }
            let next = node.flows.iter().chain(&node.held_by).map(|next| self.find(*next));
            pending.extend(next.filter(|next| seen.insert(*next)));
        }
        false
    }

    /// Whether each node is reached from `var` along `ways`; not `var`.
    pub fn reached(&self, var: Var, ways: Ways) -> Vec<bool> {
        let start = self.find(var);
        let mut seen = vec![false; self.nodes.len()];
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            for next in self.outward(current, ways) {
                if next != start && !std::mem::replace(&mut seen[next], true) {
                    pending.push(next);
                }
            }
        }
        seen
    }

    /// Which of `starts`, by position, reach each node along `ways`. One walk carries all of them, and only a node that
    /// got a new one goes on.
    #[must_use]
    pub fn reached_from(&self, starts: &[Var], ways: Ways) -> Vec<Set> {
        let mut reached = vec![Set::default(); self.nodes.len()];
        let mut pending = BTreeSet::new();
        for (position, start) in starts.iter().enumerate() {
            for next in self.outward(self.find(*start), ways) {
                if reached[next].insert(position) {
                    pending.insert(next);
                }
            }
        }
        while let Some(current) = pending.pop_first() {
            let of_current = std::mem::take(&mut reached[current]);
            for next in self.outward(current, ways).filter(|next| *next != current) {
                if reached[next].join(&of_current) {
                    pending.insert(next);
                }
            }
            reached[current] = of_current;
        }
        reached
    }
}

/// The longer life of two; at the same level the first reason in their order, so the choice does not depend on the
/// order the graph was built in.
fn higher(a: (Level, Reason), b: (Level, Reason)) -> (Level, Reason) {
    match a.0.cmp(&b.0) {
        std::cmp::Ordering::Less => b,
        std::cmp::Ordering::Greater => a,
        std::cmp::Ordering::Equal => (a.0, a.1.max(b.1)),
    }
}
