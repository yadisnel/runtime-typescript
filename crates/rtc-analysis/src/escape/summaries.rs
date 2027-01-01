//! The summaries of the functions and the graphs they come from.

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::Order;
use crate::escape::build::{Built, Following, build};
use crate::escape::ops::Flow;
use crate::escape::summary::Summary;
use crate::model::{FunctionId, Model};
use crate::parallel::{Before, Workers, in_turns};
use crate::reach::Reach;

/// What a turn gives: each function of a circle with its graph and its summary.
type Circle = Vec<(FunctionId, (Built, Summary))>;

/// The graphs of every function, built until no summary changes. The summaries only grow, so the result is the same
/// in any order. Each circle has a turn, and waits for those before it that its functions call.
pub(super) fn summarize(
    model: &Model<'_>,
    reach: &Reach,
    flows: &[Flow],
    (following, order): (&Following, &Order),
    workers: &dyn Workers,
) -> Vec<Built> {
    let phase = Phase::new(model, reach, flows, (following, order));
    let done = in_turns(workers, &phase.levels(), |before| phase.circle(before));
    let mut summaries = vec![Summary::default(); flows.len()];
    let mut built = vec![Built::default(); flows.len()];
    let mut early = Vec::new();
    for (circle, too_early) in done {
        for (id, (graph, summary)) in circle {
            (built[id], summaries[id]) = (graph, summary);
        }
        early.extend(too_early);
    }
    let mut dependents: Vec<BTreeSet<FunctionId>> = vec![BTreeSet::new(); flows.len()];
    for (id, graph) in built.iter().enumerate() {
        for invoked in &graph.invocations {
            dependents[invoked.function].insert(id);
        }
    }
    // A function may run one of a later circle, which others give it.
    let early = early.into_iter().filter(|(_, called)| summaries[*called] != Summary::default());
    let mut pending: BTreeSet<usize> = early.map(|(id, _)| order.places[id]).collect();
    let mut last = 0;
    while let Some(place) = order.take(&mut pending, last) {
        last = place;
        let id = order.functions[place];
        let mut graph = build(model, (id, &flows[id]), &|id| &summaries[id], following);
        for invoked in &graph.invocations {
            dependents[invoked.function].insert(id);
        }
        let summary = Summary::new(&mut graph);
        built[id] = graph;
        if summary != summaries[id] {
            summaries[id] = summary;
            pending.extend(dependents[id].iter().map(|id| order.places[*id]));
        }
    }
    built
}

struct Phase<'m, 'p> {
    model: &'m Model<'p>,
    flows: &'m [Flow],
    following: &'m Following,
    order: &'m Order,
    /// The functions that run, with those that name each other in a circle together, in order.
    circles: Vec<Vec<FunctionId>>,
    /// The turn of each function that runs, and its position there.
    turns: Vec<Option<(usize, usize)>>,
    /// The summary of a function that has none yet.
    none: Summary,
}

impl<'m, 'p> Phase<'m, 'p> {
    fn new(
        model: &'m Model<'p>,
        reach: &Reach,
        flows: &'m [Flow],
        (following, order): (&'m Following, &'m Order),
    ) -> Self {
        let run: Vec<FunctionId> = order.functions.iter().copied().filter(|id| reach.functions.contains(id)).collect();
        let circles: Vec<Vec<FunctionId>> =
            run.chunk_by(|a, b| order.circles[*a] == order.circles[*b]).map(<[FunctionId]>::to_vec).collect();
        let mut turns = vec![None; flows.len()];
        for (turn, circle) in circles.iter().enumerate() {
            for (at, id) in circle.iter().enumerate() {
                turns[*id] = Some((turn, at));
            }
        }
        Self { model, flows, following, order, circles, turns, none: Summary::default() }
    }

    /// The level of each circle: over those of the circles before it whose functions it names.
    fn levels(&self) -> Vec<usize> {
        let mut levels: Vec<usize> = Vec::with_capacity(self.circles.len());
        for (turn, circle) in self.circles.iter().enumerate() {
            let named = circle.iter().flat_map(|id| &self.order.named[*id]);
            let before = named.filter_map(|id| self.turns[*id]).filter(|(other, _)| *other < turn);
            levels.push(before.map(|(other, _)| levels[other] + 1).max().unwrap_or_default());
        }
        levels
    }

    /// The functions of a circle, built until none of their summaries changes, and those of them that asked for the
    /// summary of one of a later circle, each with that one.
    fn circle(
        &self,
        before: &Before<'_, (Circle, Vec<(FunctionId, FunctionId)>)>,
    ) -> (Circle, Vec<(FunctionId, FunctionId)>) {
        let own = &self.circles[before.turn()];
        let first = self.order.places[own[0]];
        let mut made: Vec<(Built, Summary)> = vec![Default::default(); own.len()];
        let early = RefCell::new(BTreeSet::new());
        let mut pending: BTreeSet<usize> = own.iter().map(|id| self.order.places[*id]).collect();
        let mut last = first;
        while let Some(place) = self.order.take(&mut pending, last) {
            last = place;
            let id = self.order.functions[place];
            let summary_of = |called: FunctionId| match self.turns[called] {
                Some((turn, at)) if turn == before.turn() => &made[at].1,
                Some((turn, at)) if turn < before.turn() => &before.of(turn).0[at].1.1,
                _ => {
                    early.borrow_mut().insert((id, called));
                    &self.none
                }
            };
            let mut graph = build(self.model, (id, &self.flows[id]), &summary_of, self.following);
            let summary = Summary::new(&mut graph);
            let at = place_in(own, id);
            let is_other = summary != made[at].1;
            made[at] = (graph, summary);
            if is_other {
                let calls = |graph: &Built| graph.invocations.iter().any(|invoked| invoked.function == id);
                let callers = own.iter().zip(&made).filter(|(_, (graph, _))| calls(graph));
                pending.extend(callers.map(|(caller, _)| self.order.places[*caller]));
            }
        }
        (own.iter().copied().zip(made).collect(), early.into_inner().into_iter().collect())
    }
}

/// The position of `id` in `circle`.
fn place_in(circle: &[FunctionId], id: FunctionId) -> usize {
    circle.iter().position(|own| *own == id).unwrap_or_default()
}
