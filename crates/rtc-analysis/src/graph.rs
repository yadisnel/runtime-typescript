//! What the passes ask of a graph of calls, whose nodes are numbers: which nodes reach themselves, and an order in which
//! each one comes after those that it leads to.

/// Whether each node reaches itself.
#[must_use]
pub fn recursive(edges: &[Vec<usize>]) -> Vec<bool> {
    let components = components(edges);
    let mut sizes = vec![0; edges.len()];
    for component in &components {
        sizes[*component] += 1;
    }
    (0..edges.len()).map(|node| sizes[components[node]] > 1 || edges[node].contains(&node)).collect()
}

/// The nodes, each after the ones that it leads to, except those that lead back to it.
#[must_use]
pub fn targets_first(edges: &[Vec<usize>]) -> Vec<usize> {
    let mut seen = vec![false; edges.len()];
    let mut finished = Vec::with_capacity(edges.len());
    for start in 0..edges.len() {
        walk(edges, start, &mut seen, &mut finished);
    }
    finished
}

/// The strongly connected component of each node: Kosaraju's algorithm, without recursion. A component that leads to
/// another has a lower number.
#[must_use]
pub fn components(edges: &[Vec<usize>]) -> Vec<usize> {
    let mut back = vec![Vec::new(); edges.len()];
    for (from, targets) in edges.iter().enumerate() {
        for &to in targets {
            back[to].push(from);
        }
    }
    let mut out = vec![0; edges.len()];
    let mut seen = vec![false; edges.len()];
    for (component, &start) in targets_first(edges).iter().rev().enumerate() {
        let mut members = Vec::new();
        walk(&back, start, &mut seen, &mut members);
        for member in members {
            out[member] = component;
        }
    }
    out
}

/// Adds to `finished` the nodes that `start` reaches and `seen` does not have, each after the ones it leads to.
fn walk(edges: &[Vec<usize>], start: usize, seen: &mut [bool], finished: &mut Vec<usize>) {
    if std::mem::replace(&mut seen[start], true) {
        return;
    }
    let mut stack = vec![(start, 0)];
    while let Some((node, next)) = stack.last_mut() {
        let node = *node;
        if let Some(&target) = edges[node].get(*next) {
            *next += 1;
            if !std::mem::replace(&mut seen[target], true) {
                stack.push((target, 0));
            }
        } else {
            finished.push(node);
            stack.pop();
        }
    }
}
