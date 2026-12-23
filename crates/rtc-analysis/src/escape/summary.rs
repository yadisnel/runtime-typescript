//! What a caller must know of a function: how the values at its places (its receiver, its parameters, what it
//! captures, its result) reach each other and how long each must live, its own variables left out.

use std::collections::BTreeMap;

use crate::escape::build::{Built, Given};
use crate::escape::graph::{Graph, Holder, Label, Level, Place, Reason, Target, Var};

/// The summary of a function.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Its places, in order.
    places: Vec<Place>,
    /// How long each place's values must live, whoever calls it.
    floors: Vec<(Level, Reason)>,
    /// The flows between places, and whether what flows may hold something.
    flows: Vec<(usize, usize, bool)>,
    /// The places whose values the second one's hold.
    holds: Vec<(usize, usize)>,
    /// The places whose values may be functions made here, which only the callee's code knows.
    unknown: Vec<bool>,
    /// The function values of its places it calls, with what it gives them.
    callbacks: Vec<(Holder, Given)>,
}

impl Summary {
    /// The summary of a function whose graph is `built`.
    #[must_use]
    pub fn new(built: &mut Built) -> Self {
        let mut nodes: Vec<(Place, Var)> = Vec::new();
        for (label, var) in built.labels.clone() {
            nodes.push((Place { label, content: false }, var));
            nodes.push((Place { label, content: true }, built.graph.content(var)));
        }
        let nodes: Vec<(Place, Var, Var)> =
            nodes.into_iter().map(|(place, var)| (place, built.graph.find(var), built.graph.content(var))).collect();
        let graph = &built.graph;
        let levels = graph.levels();
        let mut summary =
            Summary { callbacks: built.callbacks.iter().map(|(h, n)| (*h, *n)).collect(), ..Self::default() };
        for (index, (place, var, held_here)) in nodes.iter().enumerate() {
            summary.places.push(*place);
            summary.floors.push(levels[*var]);
            let own = |t: &Target| !matches!(t, Target::Interface(_));
            summary.unknown.push(graph.targets(*var).iter().any(own));
            let (flows, held) = (graph.reached(*var, false), graph.reached(*var, true));
            for (other, (_, to, held_there)) in nodes.iter().enumerate().filter(|(other, _)| *other != index) {
                if to == var || flows.contains(to) {
                    summary.flows.push((index, other, held_here == held_there));
                } else if held.contains(to) {
                    summary.holds.push((index, other));
                }
            }
        }
        summary
    }

    /// Its labels.
    pub fn labels(&self) -> impl Iterator<Item = Label> + '_ {
        self.places.iter().filter(|p| !p.content).map(|p| p.label)
    }

    /// The function values of its places it calls, with the most arguments.
    pub fn callbacks(&self) -> Vec<(Holder, Given)> {
        self.callbacks.clone()
    }

    /// Adds to `graph` what a call does, with each place at its node in `nodes`.
    pub fn apply(&self, graph: &mut Graph, nodes: &BTreeMap<Place, Var>) {
        let node = |index: usize| nodes[&self.places[index]];
        for (index, (level, reason)) in self.floors.iter().enumerate() {
            graph.raise(node(index), *level, *reason);
            if self.unknown[index] {
                graph.target(node(index), Target::Unknown);
            }
        }
        for (from, to, is_whole) in &self.flows {
            if !is_whole {
                graph.flow_bare(node(*from), node(*to));
            } else if self.places[*from].content && self.places[*to].content {
                graph.merge(node(*from), node(*to));
            } else {
                graph.flow(node(*from), node(*to));
            }
        }
        for (held, holder) in &self.holds {
            graph.hold(node(*held), node(*holder));
        }
    }
}
