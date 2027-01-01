//! What the values of a graph may be when they are called, carried along its flows. A node of a large program may be
//! hundreds of functions and lead to hundreds of nodes, so each function has a number in its graph, a node has a bit
//! for each one, and only a node that changed says again what it has.

use std::collections::BTreeMap;

use crate::escape::graph::{Graph, Target, Var};
use crate::model::FunctionId;

/// The targets of a graph, by number.
#[derive(Clone, Debug, Default)]
pub(super) struct Numbered {
    all: Vec<Target>,
    numbers: BTreeMap<Target, usize>,
}

impl Numbered {
    fn number(&mut self, target: Target) -> usize {
        *self.numbers.entry(target).or_insert_with(|| {
            self.all.push(target);
            self.all.len() - 1
        })
    }
}

/// Some numbers, as those of the targets of a graph.
#[derive(Clone, Debug, Default)]
pub struct Set(Vec<u64>);

impl Set {
    /// Whether `number` is one of them.
    #[must_use]
    pub fn contains(&self, number: usize) -> bool {
        self.0.get(number / 64).is_some_and(|word| word >> (number % 64) & 1 == 1)
    }

    /// Adds `number`; whether it was new.
    pub(super) fn insert(&mut self, number: usize) -> bool {
        let (word, bit) = (number / 64, 1 << (number % 64));
        if self.0.len() <= word {
            self.0.resize(word + 1, 0);
        }
        let is_new = self.0[word] & bit == 0;
        self.0[word] |= bit;
        is_new
    }

    /// Adds those of `other`; whether some was new.
    pub(super) fn join(&mut self, other: &Set) -> bool {
        if self.0.len() < other.0.len() {
            self.0.resize(other.0.len(), 0);
        }
        let mut is_new = false;
        for (own, other) in self.0.iter_mut().zip(&other.0) {
            is_new |= other & !*own != 0;
            *own |= other;
        }
        is_new
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn len(&self) -> usize {
        self.0.iter().map(|word| word.count_ones() as usize).sum()
    }

    fn numbers(&self) -> impl Iterator<Item = usize> + '_ {
        let bits = |(at, word): (usize, &u64)| {
            let word = *word;
            (0..64).filter(move |bit| word >> bit & 1 == 1).map(move |bit| at * 64 + bit)
        };
        self.0.iter().enumerate().flat_map(bits)
    }
}

impl Graph {
    /// Adds what the value of `var` may be when it is called; whether it was new. A text or a number is no function,
    /// wherever it was read from.
    pub fn target(&mut self, var: Var, target: Target) -> bool {
        let var = self.find(var);
        if self.nodes[var].is_bare {
            return false;
        }
        let number = self.numbered.number(target);
        let is_new = self.nodes[var].targets.insert(number);
        if is_new {
            self.unspread.insert(var);
        }
        is_new
    }

    /// What the value of `var` may be when it is called, in order.
    pub fn targets(&self, var: Var) -> Vec<Target> {
        let set = &self.nodes[self.find(var)].targets;
        let mut targets: Vec<Target> = set.numbers().map(|number| self.numbered.all[number]).collect();
        targets.sort_unstable();
        targets
    }

    /// The same without those of `read`, which has all of them then.
    pub fn targets_besides(&self, var: Var, read: &mut Set) -> Vec<Target> {
        let set = &self.nodes[self.find(var)].targets;
        let new = set.numbers().filter(|number| !read.contains(*number));
        let mut targets: Vec<Target> = new.map(|number| self.numbered.all[number]).collect();
        read.join(set);
        targets.sort_unstable();
        targets
    }

    /// How many functions the value of `var` may be.
    pub fn count_targets(&self, var: Var) -> usize {
        self.nodes[self.find(var)].targets.len()
    }

    /// Carries what values may be when called along the flows, until nothing changes.
    pub fn spread_targets(&mut self) {
        while let Some(var) = self.unspread.pop_first() {
            // The node that it was merged into is here too.
            if self.find(var) != var {
                continue;
            }
            let targets = std::mem::take(&mut self.nodes[var].targets);
            let flows = std::mem::take(&mut self.nodes[var].flows);
            for to in &flows {
                let to = self.find(*to);
                if to != var && !self.nodes[to].is_bare && self.nodes[to].targets.join(&targets) {
                    self.unspread.insert(to);
                }
            }
            self.nodes[var].targets = targets;
            self.nodes[var].flows = flows;
        }
    }

    /// The functions of the program that a value may be, for each node that has one.
    pub fn functions(&self) -> Vec<(Var, FunctionId)> {
        let functions = |var: Var| {
            self.targets(var).into_iter().filter_map(move |target| match target {
                Target::Function(id) | Target::Made(id) => Some((var, id)),
                _ => None,
            })
        };
        self.roots().flat_map(functions).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::escape::graph::Ways;

    use super::*;

    /// More than the bits of a word.
    const MANY: usize = 150;

    #[test]
    fn a_text_is_no_function_nor_is_what_it_flows_to() {
        let mut graph = Graph::default();
        let [thrown, text, shown, direct] = std::array::from_fn(|_| graph.node());
        graph.set_bare(text);
        graph.target(thrown, Target::Unknown);
        graph.flow(thrown, text);
        graph.flow(text, shown);
        graph.flow(thrown, direct);
        graph.spread_targets();
        assert!(!graph.target(text, Target::Unknown));
        assert_eq!([thrown, text, shown, direct].map(|var| graph.count_targets(var)), [1, 0, 0, 1]);
    }

    #[test]
    fn one_walk_finds_what_a_walk_from_each_node_does() {
        let mut graph = Graph::default();
        let vars: Vec<Var> = (0..MANY).map(|_| graph.node()).collect();
        for at in 0..MANY {
            graph.flow(vars[at], vars[(at * 7 + 3) % MANY]);
            if at % 5 == 0 {
                graph.hold(vars[at], vars[(at * 11 + 1) % MANY]);
            }
            if at % 9 == 0 {
                graph.flow_bare(vars[at], vars[(at * 13 + 2) % MANY]);
            }
        }
        for ways in [Ways::Flows, Ways::Held, Ways::HeldWhole] {
            let together = graph.reached_from(&vars, ways);
            for (position, start) in vars.iter().enumerate() {
                let alone = graph.reached(*start, ways);
                for (to, is_reached) in alone.iter().enumerate().filter(|(to, _)| *to != graph.find(*start)) {
                    assert_eq!(together[to].contains(position), *is_reached, "{ways:?} {start} {to}");
                }
            }
        }
    }

    #[test]
    fn a_node_has_what_flows_to_it_through_circles_and_merges() {
        let mut graph = Graph::default();
        let vars: Vec<Var> = (0..5).map(|_| graph.node()).collect();
        for id in (0..MANY).rev() {
            graph.target(vars[0], Target::Made(id));
        }
        for (from, to) in [(0, 1), (1, 2), (2, 1), (2, 3)] {
            graph.flow(vars[from], vars[to]);
        }
        graph.spread_targets();
        let all: Vec<Target> = (0..MANY).map(Target::Made).collect();
        assert_eq!(graph.targets(vars[3]), all);
        assert_eq!((graph.count_targets(vars[3]), graph.count_targets(vars[4])), (MANY, 0));

        // What comes later goes the same ways, and so does what a new flow or a merge brings.
        assert!(graph.target(vars[2], Target::Unknown) && !graph.target(vars[2], Target::Unknown));
        graph.flow(vars[3], vars[4]);
        graph.spread_targets();
        assert_eq!((graph.count_targets(vars[1]), graph.count_targets(vars[4])), (MANY + 1, MANY + 1));
        let (other, after) = (graph.node(), graph.node());
        graph.flow(other, after);
        graph.merge(vars[4], other);
        graph.spread_targets();
        assert_eq!(
            graph.targets(after),
            graph.targets(vars[0]).into_iter().chain([Target::Unknown]).collect::<Vec<_>>()
        );
    }
}
