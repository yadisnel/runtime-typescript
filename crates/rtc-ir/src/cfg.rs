//! The control flow graph of a function, for the verifier and the passes.
//!
//! An instruction with an unwind edge leaves its block in the middle, and its value does not exist in the block that
//! receives the error. The graph therefore splits each block after every such instruction: its nodes are these
//! pieces, and dominance between them is exact.

use crate::func::{Function, is_of_library};
use crate::inst::{Op, Value};

/// A place of a function: a node of the graph, and a position in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    node: usize,
    position: usize,
}

/// The graph of a function whose edges all go to blocks it has.
#[derive(Debug)]
pub struct Cfg {
    nodes: Nodes,
    /// The immediate dominator of each node; none for the nodes no path reaches.
    dominators: Vec<Option<usize>>,
    /// The order in which a walk finishes the nodes, reversed: a node comes after its dominators.
    order: Vec<usize>,
}

/// The nodes of a function and where each one goes.
#[derive(Debug)]
struct Nodes {
    /// The node each instruction is in, by block and position.
    of_insts: Vec<Vec<usize>>,
    /// The first node of each block.
    firsts: Vec<usize>,
    /// The block of each node.
    blocks: Vec<usize>,
    /// The nodes each one goes to.
    successors: Vec<Vec<usize>>,
}

impl Nodes {
    fn new(function: &Function) -> Self {
        let mut of_insts = Vec::with_capacity(function.blocks.len());
        let mut firsts = Vec::with_capacity(function.blocks.len());
        let mut blocks = Vec::new();
        for (block, data) in function.blocks.iter().enumerate() {
            firsts.push(blocks.len());
            blocks.push(block);
            let mut of_block = Vec::with_capacity(data.insts.len());
            for inst in &data.insts {
                of_block.push(blocks.len() - 1);
                if inst.unwind.is_some() && !inst.op.is_terminator() {
                    blocks.push(block);
                }
            }
            of_insts.push(of_block);
        }
        let mut successors: Vec<Vec<usize>> = vec![Vec::new(); blocks.len()];
        for (block, data) in function.blocks.iter().enumerate() {
            for (inst, &node) in data.insts.iter().zip(&of_insts[block]) {
                inst.each_edge(|edge| successors[node].push(firsts[edge.block.0 as usize]));
                if inst.unwind.is_some() && !inst.op.is_terminator() {
                    successors[node].push(node + 1);
                }
            }
        }
        Self { of_insts, firsts, blocks, successors }
    }

    /// The blocks of `order`, some of its nodes, by the first node of each.
    fn blocks_of(&self, order: &[usize]) -> Vec<usize> {
        order
            .iter()
            .map(|node| (self.blocks[*node], node))
            .filter(|(b, n)| self.firsts[*b] == **n)
            .map(|(b, _)| b)
            .collect()
    }
}

/// The blocks of `function` that a path from the entry reaches, each after the blocks that dominate it: those of
/// [`Cfg::blocks_in_order`], without the rest of the graph.
#[must_use]
pub fn blocks_in_order(function: &Function) -> Vec<usize> {
    let nodes = Nodes::new(function);
    nodes.blocks_of(&reverse_postorder(&nodes.successors))
}

impl Cfg {
    /// The graph of `function`.
    #[must_use]
    pub fn new(function: &Function) -> Self {
        let nodes = Nodes::new(function);
        let order = reverse_postorder(&nodes.successors);
        let dominators = dominators(&nodes.successors, &order);
        Self { nodes, dominators, order }
    }

    /// Whether a path from the entry reaches the block.
    #[must_use]
    pub fn is_reachable(&self, block: usize) -> bool {
        self.dominators[self.nodes.firsts[block]].is_some()
    }

    /// The reachable blocks, each after the blocks that dominate it.
    #[must_use]
    pub fn blocks_in_order(&self) -> Vec<usize> {
        self.nodes.blocks_of(&self.order)
    }

    /// The first block of the text that a loop can go through without a `preempt_check`. A loop of the standard library,
    /// whose jumps are of its `files`, may have none.
    #[must_use]
    pub fn unpolled_loop(&self, function: &Function, files: &[String]) -> Option<usize> {
        let mut polls = vec![false; self.nodes.blocks.len()];
        for (data, nodes) in function.blocks.iter().zip(&self.nodes.of_insts) {
            for (inst, &node) in data.insts.iter().zip(nodes) {
                let is_free = || !inst.op.edges().is_empty() && is_of_library(files, inst.span);
                polls[node] |= matches!(inst.op, Op::PreemptCheck) || is_free();
            }
        }
        // A node that no loop without polls goes through loses its predecessors one after the other.
        let mut waits = vec![0_usize; polls.len()];
        let silent = |node: &usize| !polls[*node];
        for node in (0..polls.len()).filter(silent) {
            for &next in &self.nodes.successors[node] {
                waits[next] += 1;
            }
        }
        let mut free: Vec<usize> = (0..polls.len()).filter(silent).filter(|n| waits[*n] == 0).collect();
        let mut left: Vec<bool> = polls.iter().map(|p| !p).collect();
        while let Some(node) = free.pop() {
            left[node] = false;
            for &next in &self.nodes.successors[node] {
                waits[next] -= 1;
                if waits[next] == 0 && left[next] {
                    free.push(next);
                }
            }
        }
        left.iter().position(|l| *l).map(|node| self.nodes.blocks[node])
    }

    fn dominates(&self, a: Place, b: Place) -> bool {
        if a.node == b.node {
            return a.position <= b.position;
        }
        let mut node = b.node;
        while let Some(up) = self.dominators[node].filter(|up| *up != node) {
            if up == a.node {
                return true;
            }
            node = up;
        }
        false
    }
}

/// Where each value of a function is defined.
#[derive(Debug)]
pub struct Definitions {
    places: Vec<Option<Place>>,
    /// The values defined twice, each with the block of its second definition.
    pub repeated: Vec<(usize, Value)>,
}

impl Definitions {
    /// The definitions of `function`, whose graph is `cfg`.
    #[must_use]
    pub fn new(function: &Function, cfg: &Cfg) -> Self {
        let mut out = Self { places: Vec::new(), repeated: Vec::new() };
        for param in &function.params {
            out.define(0, param.value, Place { node: 0, position: 0 });
        }
        for (block, data) in function.blocks.iter().enumerate() {
            for param in &data.params {
                out.define(block, param.value, Place { node: cfg.nodes.firsts[block], position: 0 });
            }
            for (position, inst) in data.insts.iter().enumerate() {
                let Some(value) = inst.result else { continue };
                // The value of an instruction that can unwind is in the piece of the block after it.
                let node = cfg.nodes.of_insts[block][position] + usize::from(inst.unwind.is_some());
                out.define(block, value, Place { node, position: position + 1 });
            }
        }
        out
    }

    fn define(&mut self, block: usize, value: Value, place: Place) {
        let index = value.0 as usize;
        if self.places.len() <= index {
            self.places.resize(index + 1, None);
        }
        if self.places[index].is_some() {
            self.repeated.push((block, value));
        } else {
            self.places[index] = Some(place);
        }
    }

    /// Whether some instruction or parameter defines `value`.
    #[must_use]
    pub fn is_defined(&self, value: Value) -> bool {
        self.places.get(value.0 as usize).is_some_and(Option::is_some)
    }

    /// Whether `value` exists on every path that reaches the instruction at `position` of `block`.
    #[must_use]
    pub fn reaches(&self, cfg: &Cfg, value: Value, block: usize, position: usize) -> bool {
        let use_at = Place { node: cfg.nodes.of_insts[block][position], position };
        self.places.get(value.0 as usize).copied().flatten().is_some_and(|place| cfg.dominates(place, use_at))
    }
}

/// The nodes a walk from the first one reaches, each before the nodes only it leads to.
fn reverse_postorder(successors: &[Vec<usize>]) -> Vec<usize> {
    let mut seen = vec![false; successors.len()];
    let mut order = Vec::new();
    let mut stack = vec![(0, 0)];
    seen[0] = true;
    while let Some((node, next)) = stack.pop() {
        if let Some(&successor) = successors[node].get(next) {
            stack.push((node, next + 1));
            if !seen[successor] {
                seen[successor] = true;
                stack.push((successor, 0));
            }
        } else {
            order.push(node);
        }
    }
    order.reverse();
    order
}

/// The immediate dominator of each node, itself for the first one: the algorithm of Cooper, Harvey and Kennedy.
fn dominators(successors: &[Vec<usize>], order: &[usize]) -> Vec<Option<usize>> {
    let mut rank = vec![usize::MAX; successors.len()];
    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); successors.len()];
    for (position, &node) in order.iter().enumerate() {
        rank[node] = position;
        for &successor in &successors[node] {
            predecessors[successor].push(node);
        }
    }
    let mut out: Vec<Option<usize>> = vec![None; successors.len()];
    out[0] = Some(0);
    let mut changed = true;
    while changed {
        changed = false;
        for &node in &order[1..] {
            let known = predecessors[node].iter().copied().filter(|p| out[*p].is_some());
            let new = known.reduce(|a, b| common(&out, &rank, a, b));
            if new != out[node] {
                out[node] = new;
                changed = true;
            }
        }
    }
    out
}

/// The closest node that dominates both `a` and `b`, which have dominators.
fn common(dominators: &[Option<usize>], rank: &[usize], a: usize, b: usize) -> usize {
    let (mut a, mut b) = (a, b);
    while a != b {
        let later = if rank[a] > rank[b] { &mut a } else { &mut b };
        *later = dominators[*later].unwrap_or(0);
    }
    a
}
