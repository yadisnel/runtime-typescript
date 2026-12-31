//! What a caller must know of a function: how the values at its places (its receiver, its parameters, what it
//! captures, its result) reach each other and how long each must live, its own variables left out.

use std::collections::{BTreeMap, BTreeSet};

use crate::escape::build::{Built, Given};
use crate::escape::graph::{Graph, Holder, Label, Life, Place, Target, Var, Ways};
use crate::escape::ops::Member;

/// The summary of a function.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Its places, in order.
    places: Vec<Place>,
    /// How long each place's values must live, whoever calls it.
    floors: Vec<Life>,
    /// The flows between places, and whether what flows may hold something.
    flows: Vec<(usize, usize, bool)>,
    /// The places whose values the second one's hold, and whether they may be any of them: a text and nothing else goes
    /// to some.
    holds: Vec<(usize, usize, bool)>,
    /// What the value of each place may be when it is called, besides what the callers give.
    targets: Vec<BTreeSet<Target>>,
    /// The function values of its places it calls, with what it gives them.
    callbacks: Vec<((Holder, Member), Given)>,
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
        // Many places have the same node: the values of each go to the next one and those of the last to the first, and
        // only the first says where else they go.
        let mut same: BTreeMap<Var, Vec<usize>> = BTreeMap::new();
        for (index, (place, var, _)) in nodes.iter().enumerate() {
            summary.places.push(*place);
            summary.floors.push(levels[*var]);
            summary.targets.push(if place.is_own() { BTreeSet::new() } else { outside(&graph.targets(*var)) });
            same.entry(*var).or_default().push(index);
        }
        for (var, places) in &same {
            let next = places.iter().cycle().skip(1);
            summary.flows.extend(places.iter().zip(next).filter(|(a, b)| a != b).map(|(a, b)| (*a, *b, true)));
            let [flows, held, whole] = [Ways::Flows, Ways::Held, Ways::HeldWhole].map(|ways| graph.reached(*var, ways));
            for (to, others) in same.iter().filter(|(to, _)| *to != var) {
                let (from, to_place) = (places[0], others[0]);
                let is_alias = nodes[from].2 == nodes[to_place].2;
                if flows[*to] {
                    summary.flows.push((from, to_place, is_alias));
                }
                // A flow of a text asks nothing of the rest, which the same place may hold too.
                if held[*to] && !(flows[*to] && (is_alias || !whole[*to])) {
                    summary.holds.push((from, to_place, whole[*to]));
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
    pub fn callbacks(&self) -> Vec<((Holder, Member), Given)> {
        self.callbacks.clone()
    }

    /// Adds to `graph` what a call does, with each place at its node in `nodes`.
    pub fn apply(&self, graph: &mut Graph, nodes: &BTreeMap<Place, Var>) {
        let of_places: Vec<Var> = self.places.iter().map(|place| nodes[place]).collect();
        let node = |index: usize| of_places[index];
        for (index, life) in self.floors.iter().enumerate() {
            graph.raise_to(node(index), *life);
            for target in &self.targets[index] {
                graph.target(node(index), *target);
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
        for (held, holder, is_whole) in &self.holds {
            if *is_whole {
                graph.hold(node(*held), node(*holder));
            } else {
                graph.hold_bare(node(*held), node(*holder));
            }
        }
    }
}

/// What the functions `targets` of a function are for its callers.
fn outside(targets: &[Target]) -> BTreeSet<Target> {
    let seen = targets.iter().filter_map(|target| match target {
        Target::Function(id) | Target::Made(id) => Some(Target::Made(*id)),
        Target::Settle(_) | Target::Settler => Some(Target::Settler),
        Target::Unknown => Some(Target::Unknown),
        Target::Interface(_) => None,
    });
    seen.collect()
}
