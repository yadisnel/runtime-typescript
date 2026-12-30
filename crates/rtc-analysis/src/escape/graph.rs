//! The connection graph of one function (008 research R1). A node stands for a variable, the result of an expression
//! or what an object holds; its level is how long the values in it must live. A flow `a -> b` makes the values of
//! `a` live as long as `b` asks, and since both may then name one object, what they hold is one node.

use std::collections::BTreeSet;

use rtc_types::ir::SymbolId;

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

/// What a value that is called may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// A function of the program.
    Function(FunctionId),
    /// The function value the interface node of this index holds.
    Interface(Place),
    /// The function that settles the promise in a node.
    Settle(Var),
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
    CallbackArgument(Holder, usize),
    /// The result of those calls.
    CallbackReturn(Holder),
    /// What it throws.
    CallbackThrow(Holder),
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
}

/// A label's node, or the node of what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    /// The label.
    pub label: Label,
    /// Whether it is what the label's value holds.
    pub content: bool,
}

impl Place {
    /// Where a function value read from this place is, when calls to it are left to the callers.
    pub fn holder(self) -> Option<Holder> {
        match self.label {
            Label::This => Some(Holder::This(self.content)),
            Label::Param(i) => Some(Holder::Param(i, self.content)),
            Label::Captured(s) => Some(Holder::Captured(s, self.content)),
            _ => None,
        }
    }
}

impl Holder {
    /// Its place.
    pub fn place(self) -> Place {
        match self {
            Holder::This(content) => Place { label: Label::This, content },
            Holder::Param(i, content) => Place { label: Label::Param(i), content },
            Holder::Captured(s, content) => Place { label: Label::Captured(s), content },
        }
    }
}

#[derive(Clone, Debug, Default)]
struct NodeData {
    floor: (Level, Reason),
    /// Where its values go.
    flows: Vec<Var>,
    /// What holds its values without being an alias of them: a closure for a variable it captures.
    held_by: Vec<Var>,
    /// The node of what its values hold; its own for a node of that kind.
    content: Option<Var>,
    /// The nodes whose values hold this one's.
    holders: Vec<Var>,
    /// Whether its values hold nothing.
    is_bare: bool,
    targets: BTreeSet<Target>,
}

/// The graph.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    nodes: Vec<NodeData>,
    /// The node each one was merged into.
    parents: Vec<Var>,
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
    pub(super) fn floors(&self) -> Vec<(Level, Reason)> {
        self.nodes.iter().map(|node| node.floor).collect()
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
        self.nodes[content].holders.push(var);
        self.nodes[var].content = Some(content);
        content
    }

    /// Says that the values of `var` hold nothing, before anything flows to it or from it.
    pub fn set_bare(&mut self, var: Var) {
        let var = self.find(var);
        self.nodes[var].is_bare = true;
    }

    /// Adds the flow `from -> to`; whether the graph changed.
    pub fn flow(&mut self, from: Var, to: Var) -> bool {
        let (from, to) = (self.find(from), self.find(to));
        if from == to || self.nodes[from].flows.contains(&to) {
            return false;
        }
        self.nodes[from].flows.push(to);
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
        if held == holder || self.nodes[held].held_by.contains(&holder) {
            return false;
        }
        self.nodes[held].held_by.push(holder);
        true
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
        node.floor = higher(node.floor, data.floor);
        node.flows.extend(data.flows);
        node.held_by.extend(data.held_by);
        node.holders.extend(data.holders);
        node.is_bare &= data.is_bare;
        node.targets.extend(data.targets);
        true
    }

    /// Makes the values of `var` live at least as long as `level`; whether the graph changed.
    pub fn raise(&mut self, var: Var, level: Level, reason: Reason) -> bool {
        let var = self.find(var);
        let floor = higher(self.nodes[var].floor, (level, reason));
        std::mem::replace(&mut self.nodes[var].floor, floor) != floor
    }

    /// Raises `var` and what it holds.
    pub fn raise_all(&mut self, var: Var, level: Level, reason: Reason) -> bool {
        let content = self.content(var);
        self.raise(var, level, reason) | self.raise(content, level, reason)
    }

    /// Adds what the value of `var` may be when it is called; whether it was new.
    pub fn target(&mut self, var: Var, target: Target) -> bool {
        let var = self.find(var);
        self.nodes[var].targets.insert(target)
    }

    /// What the value of `var` may be when it is called.
    pub fn targets(&self, var: Var) -> &BTreeSet<Target> {
        &self.nodes[self.find(var)].targets
    }

    /// Carries what values may be when called along the flows, until nothing changes.
    pub fn spread_targets(&mut self) {
        let mut pending: Vec<Var> = (0..self.nodes.len()).filter(|v| !self.nodes[*v].targets.is_empty()).collect();
        while let Some(var) = pending.pop() {
            let targets = self.nodes[var].targets.clone();
            for to in self.nodes[var].flows.clone() {
                let to = self.find(to);
                let before = self.nodes[to].targets.len();
                self.nodes[to].targets.extend(targets.iter().copied());
                if self.nodes[to].targets.len() > before {
                    pending.push(to);
                }
            }
        }
    }

    /// The level of every node, with its reason: the highest floor among the nodes that hold its values.
    pub fn levels(&self) -> Vec<(Level, Reason)> {
        let mut holds: Vec<Vec<Var>> = vec![Vec::new(); self.nodes.len()];
        for var in self.roots() {
            for holder in self.outward(var, true) {
                holds[holder].push(var);
            }
        }
        let mut levels: Vec<(Level, Reason)> = self.nodes.iter().map(|n| n.floor).collect();
        let mut pending: Vec<Var> = self.roots().collect();
        while let Some(var) = pending.pop() {
            for held in &holds[var] {
                let level = higher(levels[*held], levels[var]);
                if level != levels[*held] {
                    levels[*held] = level;
                    pending.push(*held);
                }
            }
        }
        levels
    }

    fn roots(&self) -> impl Iterator<Item = Var> + '_ {
        (0..self.nodes.len()).filter(|v| self.parents[*v] == *v)
    }

    /// The nodes that ask the values of `var` to live as long as theirs: the ones they flow to, and with `held` the
    /// ones that hold them otherwise.
    pub(super) fn outward(&self, var: Var, held: bool) -> impl Iterator<Item = Var> + '_ {
        let node = &self.nodes[var];
        let other = node.held_by.iter().chain(&node.holders).filter(move |_| held);
        node.flows.iter().chain(other).map(|v| self.find(*v))
    }

    /// Whether an object or a closure may hold the values of `var`.
    pub fn is_held(&self, var: Var) -> bool {
        let start = self.find(var);
        let holds =
            |v: Var| self.nodes[v].content.map(|c| self.find(c)) == Some(v) || !self.nodes[v].held_by.is_empty();
        holds(start) || self.reached(start, false).iter().enumerate().any(|(var, reached)| *reached && holds(var))
    }

    /// Whether each node is reached from `var` along flows, and with `held` along every way a value is held, `var` left
    /// out.
    pub fn reached(&self, var: Var, held: bool) -> Vec<bool> {
        let start = self.find(var);
        let mut seen = vec![false; self.nodes.len()];
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            for next in self.outward(current, held) {
                if next != start && !std::mem::replace(&mut seen[next], true) {
                    pending.push(next);
                }
            }
        }
        seen
    }
}

/// The longer life of two; at the same level the first reason in their order, so the choice does not depend on the
/// order the graph was built in.
pub fn higher(a: (Level, Reason), b: (Level, Reason)) -> (Level, Reason) {
    match a.0.cmp(&b.0) {
        std::cmp::Ordering::Less => b,
        std::cmp::Ordering::Greater => a,
        std::cmp::Ordering::Equal => (a.0, a.1.max(b.1)),
    }
}
