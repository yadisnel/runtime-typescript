//! The graph of a function once nothing more is added to it. What its callers ask changes only how long values live,
//! so the nodes and what holds what are read once and each question starts from the same floors.

use crate::escape::graph::{Graph, Level, Reason, Var, higher};

/// How long the values of a node live, and why.
pub type Life = (Level, Reason);

/// The nodes of a [`Graph`] that no longer changes.
#[derive(Clone, Debug, Default)]
pub struct Settled {
    /// The node each one is, after the merges.
    nodes: Vec<Var>,
    /// The node of what the values of each one hold, if it has one.
    contents: Vec<Option<Var>>,
    floors: Vec<Life>,
    /// The nodes that must live as long as each one.
    held: Vec<Vec<Var>>,
}

impl Settled {
    /// The nodes of `graph`.
    #[must_use]
    pub fn new(graph: &Graph) -> Self {
        let nodes: Vec<Var> = (0..graph.len()).map(|var| graph.find(var)).collect();
        let mut held = vec![Vec::new(); nodes.len()];
        for var in nodes.iter().enumerate().filter(|(var, node)| var == *node).map(|(var, _)| var) {
            for holder in graph.outward(var, true) {
                held[holder].push(var);
            }
        }
        for vars in &mut held {
            vars.sort_unstable();
            vars.dedup();
        }
        let contents = nodes.iter().map(|node| graph.known_content(*node)).collect();
        Self { contents, floors: graph.floors(), held, nodes }
    }

    /// The node `var` is.
    #[must_use]
    pub fn find(&self, var: Var) -> Var {
        self.nodes[var]
    }

    /// The node of what the values of `var` hold, if it has one.
    #[must_use]
    pub fn content(&self, var: Var) -> Option<Var> {
        self.contents[var]
    }

    /// How long the values of every node live when each node of `asked` must live at least as long as it says.
    #[must_use]
    pub fn lives(&self, asked: impl IntoIterator<Item = (Var, Life)>) -> Vec<Life> {
        let mut lives = self.floors.clone();
        for (var, life) in asked {
            let node = self.find(var);
            lives[node] = higher(lives[node], life);
        }
        let raised = |var: &Var| lives[*var] != Life::default() && !self.held[*var].is_empty();
        let mut pending: Vec<Var> = (0..lives.len()).filter(raised).collect();
        while let Some(var) = pending.pop() {
            for held in &self.held[var] {
                let life = higher(lives[*held], lives[var]);
                if life != lives[*held] {
                    lives[*held] = life;
                    pending.push(*held);
                }
            }
        }
        lives
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: Life = (Level::Request, Reason::Caller);
    const CORE: Life = (Level::Core, Reason::Native);

    #[test]
    fn a_question_leaves_the_floors_as_they_were() {
        let mut graph = Graph::default();
        let (from, to) = (graph.node(), graph.node());
        graph.flow(from, to);
        let settled = Settled::new(&graph);
        assert_eq!(settled.lives([(to, CORE)])[settled.find(from)], CORE);
        assert_eq!(settled.lives([(to, REQUEST)])[settled.find(from)], REQUEST);
        assert_eq!(settled.lives([])[settled.find(from)], Life::default());
    }

    #[test]
    fn it_answers_what_the_graph_does() {
        let mut graph = Graph::default();
        let vars: Vec<Var> = (0..6).map(|_| graph.node()).collect();
        graph.flow(vars[0], vars[1]);
        graph.flow(vars[1], vars[2]);
        graph.flow(vars[2], vars[0]);
        graph.hold(vars[3], vars[1]);
        graph.flow_bare(vars[4], vars[3]);
        graph.raise(vars[5], Level::Core, Reason::ModuleBinding);
        let settled = Settled::new(&graph);
        for var in &vars {
            let mut raised = graph.clone();
            raised.raise(*var, REQUEST.0, REQUEST.1);
            assert_eq!(settled.lives([(*var, REQUEST)]), raised.levels(), "{var}");
        }
        assert_eq!(settled.content(vars[0]), settled.content(vars[2]));
        assert_eq!(settled.content(vars[4]), None);
    }
}
