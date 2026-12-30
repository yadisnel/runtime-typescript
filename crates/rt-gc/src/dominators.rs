//! The dominators of a graph: the last node that is in every way from the start to another one. What an object keeps
//! alive is what it dominates (053 FR-013).
//!
//! The algorithm is Semi-NCA (Georgiadis, "Linear-Time Algorithms for Dominators and Related Problems", 2005), with the
//! paths of Lengauer and Tarjan. Nothing here is recursive, because a list of objects can be as long as the heap.

/// The nodes that each node goes to, one after another.
#[derive(Debug, Default)]
pub(crate) struct Graph {
    /// Where the targets of each node end.
    pub(crate) ends: Vec<u32>,
    pub(crate) targets: Vec<u32>,
}

/// The place of a node in `ends`, `targets` and the other lists.
fn at(node: u32) -> usize {
    node as usize
}

/// What no node is.
const NONE: u32 = u32::MAX;

impl Graph {
    fn len(&self) -> usize {
        self.ends.len()
    }

    /// The nodes that `node` goes to.
    fn of(&self, node: u32) -> &[u32] {
        let start = at(node).checked_sub(1).map_or(0, |previous| self.ends[previous]);
        &self.targets[at(start)..at(self.ends[at(node)])]
    }

    /// The same graph with its arrows the other way round.
    fn reversed(&self) -> Self {
        let mut ends = vec![0; self.len()];
        for target in &self.targets {
            ends[at(*target)] += 1;
        }
        let mut sum = 0;
        for end in &mut ends {
            sum += *end;
            *end = sum;
        }
        // Filled from its end, each list leaves its place in `next` at its start.
        let mut next = ends.clone();
        let mut targets = vec![0; self.targets.len()];
        for node in 0..u32::try_from(self.len()).unwrap_or(NONE) {
            for target in self.of(node) {
                next[at(*target)] -= 1;
                targets[at(next[at(*target)])] = node;
            }
        }
        Self { ends, targets }
    }
}

/// The nodes in the order in which a walk finds them, and the tree of the walk. Number 0 is the start, from which the
/// walk goes to the roots; node `n` is that of `nodes[number - 1]`.
struct Walk {
    nodes: Vec<u32>,
    /// The number of each node.
    numbers: Vec<u32>,
    /// The number from which the walk came to each number.
    parents: Vec<u32>,
}

impl Walk {
    /// Walks from the roots, and then from every node that they do not reach.
    fn of(graph: &Graph, roots: &[u32]) -> Self {
        let count = graph.len();
        let mut walk = Self { nodes: Vec::with_capacity(count), numbers: vec![NONE; count], parents: vec![0] };
        // The nodes on the way, with how many of their targets the walk has seen.
        let mut way: Vec<(u32, usize)> = Vec::new();
        let others = 0..u32::try_from(count).unwrap_or(NONE);
        for start in roots.iter().copied().chain(others) {
            walk.enter(start, 0, &mut way);
            while let Some((node, seen)) = way.last_mut() {
                let (node, target) = (*node, graph.of(*node).get(*seen).copied());
                *seen += 1;
                match target {
                    Some(target) => walk.enter(target, walk.numbers[at(node)], &mut way),
                    None => drop(way.pop()),
                }
            }
        }
        walk
    }

    fn enter(&mut self, node: u32, parent: u32, way: &mut Vec<(u32, usize)>) {
        if self.numbers[at(node)] == NONE {
            self.nodes.push(node);
            self.numbers[at(node)] = u32::try_from(self.nodes.len()).unwrap_or(NONE);
            self.parents.push(parent);
            way.push((node, 0));
        }
    }
}

/// The forest of the numbers whose semidominator is known.
struct Forest {
    /// The next one up, which jumps over those that were looked at.
    ancestors: Vec<u32>,
    /// The number with the least semidominator between each one and its ancestor.
    labels: Vec<u32>,
    semis: Vec<u32>,
    path: Vec<u32>,
}

impl Forest {
    /// The least semidominator on the way up from `number` through those from `linked` on.
    fn least(&mut self, number: u32, linked: u32) -> u32 {
        let mut top = number;
        while self.ancestors[at(top)] >= linked {
            self.path.push(top);
            top = self.ancestors[at(top)];
        }
        while let Some(below) = self.path.pop() {
            self.ancestors[at(below)] = self.ancestors[at(top)];
            let (upper, own) = (self.labels[at(top)], self.labels[at(below)]);
            if self.semis[at(upper)] < self.semis[at(own)] {
                self.labels[at(below)] = upper;
            }
            top = below;
        }
        self.semis[at(self.labels[at(top)])]
    }
}

/// What each node keeps alive: the sum of `sizes` of the nodes that it dominates, its own included. The roots are kept
/// from outside, as are the nodes that no root reaches.
pub(crate) fn retained(graph: &Graph, roots: &[u32], sizes: &[u32]) -> Vec<u64> {
    let walk = Walk::of(graph, roots);
    let sources = graph.reversed();
    let mut is_root = vec![false; graph.len()];
    for root in roots {
        is_root[at(*root)] = true;
    }
    let numbers: Vec<u32> = (0..=u32::try_from(graph.len()).unwrap_or(NONE - 1)).collect();
    let mut forest =
        Forest { ancestors: walk.parents.clone(), labels: numbers.clone(), semis: numbers, path: Vec::new() };
    for (index, node) in walk.nodes.iter().enumerate().rev() {
        let number = u32::try_from(index + 1).unwrap_or(NONE);
        let parent = walk.parents[index + 1];
        let mut semi = if is_root[at(*node)] { 0 } else { parent };
        for source in sources.of(*node) {
            semi = semi.min(forest.least(walk.numbers[at(*source)], number + 1));
        }
        forest.semis[index + 1] = semi;
    }
    let mut dominators = walk.parents;
    for number in 1..dominators.len() {
        let mut dominator = dominators[number];
        while dominator > forest.semis[number] {
            dominator = dominators[at(dominator)];
        }
        dominators[number] = dominator;
    }
    let mut totals: Vec<u64> = vec![0; graph.len()];
    for (index, node) in walk.nodes.iter().enumerate().rev() {
        totals[at(*node)] += u64::from(sizes[at(*node)]);
        // A dominator has a lower number, so this node has all of its own by now.
        if let Some(above) = dominators[index + 1].checked_sub(1) {
            totals[at(walk.nodes[at(above)])] += totals[at(*node)];
        }
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(targets: &[&[u32]]) -> Graph {
        let mut graph = Graph::default();
        for own in targets {
            graph.targets.extend(*own);
            graph.ends.push(u32::try_from(graph.targets.len()).expect("a small graph"));
        }
        graph
    }

    /// What each node keeps alive by the definition: what the roots do not reach without it.
    fn by_definition(graph: &Graph, roots: &[u32]) -> Vec<u64> {
        let count = u32::try_from(graph.len()).expect("a small graph");
        let reached = |without: u32| {
            let mut seen = vec![false; graph.len()];
            let mut left: Vec<u32> = roots.to_vec();
            while let Some(node) = left.pop() {
                if node != without && !std::mem::replace(&mut seen[at(node)], true) {
                    left.extend(graph.of(node));
                }
            }
            seen
        };
        let whole = reached(NONE);
        let lost = |node| whole.iter().zip(reached(node)).filter(|(before, after)| **before && !after).count();
        (0..count).map(|node| lost(node) as u64).collect()
    }

    #[test]
    fn a_node_keeps_what_only_it_reaches() {
        // 0 goes to 1 and 2, both of which go to 3, which goes to 4; 5 is of another root.
        let shared = graph(&[&[1, 2], &[3], &[3], &[4], &[], &[]]);
        assert_eq!(retained(&shared, &[0, 5], &[1, 2, 3, 4, 5, 6]), [15, 2, 3, 9, 5, 6]);
        assert_eq!(retained(&shared, &[0, 4, 5], &[1; 6]), [4, 1, 1, 1, 1, 1], "a root keeps itself");
        assert!(retained(&graph(&[]), &[], &[]).is_empty());
    }

    #[test]
    fn a_cycle_that_no_root_reaches_is_kept_from_outside() {
        assert_eq!(retained(&graph(&[&[], &[2], &[1]]), &[0], &[1; 3]), [1, 2, 1]);
    }

    #[test]
    fn a_long_list_whose_nodes_go_to_its_head_takes_no_time() {
        let count = 200_000_u32;
        let mut list = Graph::default();
        for node in 0..count {
            list.targets.push(0);
            list.targets.extend((node + 1 < count).then_some(node + 1));
            list.ends.push(u32::try_from(list.targets.len()).expect("a small graph"));
        }
        let totals = retained(&list, &[0], &vec![1; at(count)]);
        assert!((0..count).all(|node| totals[at(node)] == u64::from(count - node)));
    }

    #[test]
    fn it_gives_what_the_definition_says() {
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = |below: u32| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            u32::try_from(state % u64::from(below)).expect("below a u32")
        };
        for _ in 0..500 {
            let count = 1 + random(12);
            // The walk also goes through what no root reaches, so every node has a way from the first one here.
            let mut graph = Graph::default();
            for node in 0..count {
                graph.targets.extend((node + 1 < count).then_some(node + 1));
                for _ in 0..random(4) {
                    graph.targets.push(random(count));
                }
                graph.ends.push(u32::try_from(graph.targets.len()).expect("a small graph"));
            }
            let roots = [0, random(count)];
            assert_eq!(retained(&graph, &roots, &vec![1; at(count)]), by_definition(&graph, &roots), "{graph:?}");
        }
    }
}
