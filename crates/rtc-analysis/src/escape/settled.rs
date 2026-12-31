//! The graph of a function once nothing more is added to it. What its callers ask changes only how long values live,
//! so the nodes and what holds what are read once and each question starts from the same floors.

use crate::escape::graph::{Graph, Life, Var, Ways};

/// The nodes of a [`Graph`] that no longer changes.
#[derive(Clone, Debug, Default)]
pub struct Settled {
    /// The node each one is, after the merges.
    nodes: Vec<Var>,
    /// The node of what the values of each one hold, if it has one.
    contents: Vec<Option<Var>>,
    floors: Vec<Life>,
    /// The nodes that must live as long as each one, and whether only their values that hold nothing must.
    held: Vec<Vec<(Var, bool)>>,
    /// Whether native code makes the value of each one, with the texts in it.
    natives: Vec<bool>,
}

impl Settled {
    /// The nodes of `graph`.
    #[must_use]
    pub fn new(graph: &Graph) -> Self {
        let nodes: Vec<Var> = (0..graph.len()).map(|var| graph.find(var)).collect();
        let mut held = vec![Vec::new(); nodes.len()];
        for var in nodes.iter().enumerate().filter(|(var, node)| var == *node).map(|(var, _)| var) {
            for holder in graph.outward(var, Ways::Held) {
                held[holder].push((var, true));
            }
            for holder in graph.outward(var, Ways::HeldWhole) {
                held[holder].push((var, false));
            }
        }
        for vars in &mut held {
            vars.sort_unstable();
            // What asks for all the values asks for those too.
            vars.dedup_by_key(|(var, _)| *var);
        }
        let contents = nodes.iter().map(|node| graph.known_content(*node)).collect();
        let natives = nodes.iter().map(|node| graph.is_native(*node)).collect();
        Self { contents, floors: graph.floors(), held, natives, nodes }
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
            lives[node] = lives[node].longer(life);
        }
        for (life, is_native) in lives.iter_mut().zip(&self.natives) {
            *life = if *is_native { life.together() } else { *life };
        }
        let raised = |var: &Var| lives[*var] != Life::default() && !self.held[*var].is_empty();
        let mut pending: Vec<Var> = (0..lives.len()).filter(raised).collect();
        while let Some(var) = pending.pop() {
            for (held, is_bare) in &self.held[var] {
                let life = lives[*held].longer(if *is_bare { lives[var].of_bare() } else { lives[var] });
                let life = if self.natives[*held] { life.together() } else { life };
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
    use crate::escape::graph::{Level, Reason};

    use super::*;

    const REQUEST: (Level, Reason) = (Level::Request, Reason::Caller);
    const CORE: (Level, Reason) = (Level::Core, Reason::Native);

    fn of(life: (Level, Reason)) -> Life {
        Life::of_all(life.0, life.1)
    }

    #[test]
    fn a_question_leaves_the_floors_as_they_were() {
        let mut graph = Graph::default();
        let (from, to) = (graph.node(), graph.node());
        graph.flow(from, to);
        let settled = Settled::new(&graph);
        assert_eq!(settled.lives([(to, of(CORE))])[settled.find(from)], of(CORE));
        assert_eq!(settled.lives([(to, of(REQUEST))])[settled.find(from)], of(REQUEST));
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
            assert_eq!(settled.lives([(*var, of(REQUEST))]), raised.levels(), "{var}");
        }
        assert_eq!(settled.content(vars[0]), settled.content(vars[2]));
        assert_eq!(settled.content(vars[4]), None);
    }

    #[test]
    fn a_text_that_is_kept_asks_nothing_of_the_rest() {
        let mut graph = Graph::default();
        let (made, text, native) = (graph.node(), graph.node(), graph.node());
        graph.flow_bare(made, text);
        graph.flow_bare(native, text);
        graph.set_native(native);
        graph.raise(text, CORE.0, CORE.1);
        let lives = Settled::new(&graph).lives([]);
        assert_eq!((lives[made].all.0, lives[made].bare), (Level::Frame, CORE));
        // Its texts are in the same place.
        assert_eq!(lives[native], of(CORE));
    }

    #[test]
    fn what_holds_a_value_whole_asks_for_all_of_it() {
        let mut graph = Graph::default();
        let (made, holder) = (graph.node(), graph.node());
        graph.flow_bare(made, holder);
        graph.hold(made, holder);
        graph.raise(holder, CORE.0, CORE.1);
        assert_eq!(Settled::new(&graph).lives([])[made], of(CORE));
    }
}
