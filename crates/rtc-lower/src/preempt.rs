//! Preemption points (009 FR-012): a loop polls the flag of the reactor on each turn, and so does each call of a
//! recursion, so no code runs for long without a poll. A function without loops that does not call itself ends by
//! itself and has no poll.

use std::collections::HashMap;

use rtc_ir::{Function, Inst, Op, Program};

/// Adds the preemption points to every function of `program`.
pub fn add(program: &mut Program) {
    let recursive = recursive_functions(program);
    let functions = program.modules.iter_mut().flat_map(|m| &mut m.functions);
    for (function, recursive) in functions.zip(recursive) {
        let mut places = loop_places(function);
        if recursive {
            places.push((0, 0));
        }
        places.sort_unstable();
        places.dedup();
        // From the last one, so that each place is still where it was found.
        for (block, position) in places.into_iter().rev() {
            let insts = &mut function.blocks[block].insts;
            let resumes = position == 0 && matches!(insts.first().map(|i| &i.op), Some(Op::ResumePoint(_)));
            let position = position + usize::from(resumes);
            let span = insts.get(position).map_or(function.span, |i| i.span);
            insts.insert(position, Inst { result: None, op: Op::PreemptCheck, unwind: None, js: None, span });
        }
    }
}

/// A place for the poll of each loop: before the jump that goes back, or at the start of the loop when an error is what
/// goes back.
fn loop_places(function: &Function) -> Vec<(usize, usize)> {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        New,
        Open,
        Done,
    }
    let edges = |block: usize| -> Vec<(usize, usize)> {
        let insts = function.blocks[block].insts.iter().enumerate();
        let targets = insts.flat_map(|(at, inst)| {
            let unwind = inst.unwind.iter().map(|e| (e.block.0 as usize, 0));
            let normal = inst.op.edges().into_iter().map(move |e| (e.block.0 as usize, at));
            normal.chain(unwind).collect::<Vec<_>>()
        });
        targets.collect()
    };
    let mut states = vec![State::New; function.blocks.len()];
    let mut out = Vec::new();
    let mut stack = vec![(0, edges(0))];
    states[0] = State::Open;
    while let Some((block, pending)) = stack.last_mut() {
        let block = *block;
        let Some((target, at)) = pending.pop() else {
            states[block] = State::Done;
            stack.pop();
            continue;
        };
        match states[target] {
            State::New => {
                states[target] = State::Open;
                stack.push((target, edges(target)));
            }
            // An unwind edge has no place of its own in the block it leaves.
            State::Open if at == 0 && function.blocks[block].insts.len() > 1 => out.push((target, 0)),
            State::Open => out.push((block, at)),
            State::Done => {}
        }
    }
    out
}

/// Whether each function of the program, in order, can be called again before it returns. A call of a closure or of a
/// method can reach any function a closure or a vtable names.
pub(crate) fn recursive_functions(program: &Program) -> Vec<bool> {
    let functions: Vec<&Function> = program.modules.iter().flat_map(|m| &m.functions).collect();
    let numbers: HashMap<&str, usize> = functions.iter().enumerate().map(|(i, f)| (f.name.as_str(), i)).collect();
    // One more node stands for the calls whose function is known only at run time.
    let unknown = functions.len();
    let mut calls: Vec<Vec<usize>> = vec![Vec::new(); unknown + 1];
    for (number, function) in functions.iter().enumerate() {
        for inst in function.blocks.iter().flat_map(|b| &b.insts) {
            match &inst.op {
                Op::Call { function, .. } => calls[number].extend(numbers.get(function.as_str())),
                Op::CallIndirect { .. } | Op::CallVirtual { .. } => calls[number].push(unknown),
                Op::MakeClosure { function, .. } => calls[unknown].extend(numbers.get(function.as_str())),
                _ => {}
            }
        }
    }
    let slots = program.modules.iter().flat_map(|m| &m.vtables).flat_map(|v| &v.slots);
    calls[unknown].extend(slots.filter_map(|s| numbers.get(s.function.as_deref()?)));
    let components = components(&calls);
    let mut sizes = vec![0; calls.len()];
    for component in &components {
        sizes[*component] += 1;
    }
    (0..unknown).map(|f| sizes[components[f]] > 1 || calls[f].contains(&f)).collect()
}

/// The strongly connected component of each node: Kosaraju's algorithm, without recursion.
fn components(edges: &[Vec<usize>]) -> Vec<usize> {
    let mut back = vec![Vec::new(); edges.len()];
    for (from, targets) in edges.iter().enumerate() {
        for &to in targets {
            back[to].push(from);
        }
    }
    let mut seen = vec![false; edges.len()];
    let mut finished = Vec::new();
    for start in 0..edges.len() {
        walk(edges, start, &mut seen, &mut finished);
    }
    let mut out = vec![0; edges.len()];
    let mut seen = vec![false; edges.len()];
    for (component, &start) in finished.iter().rev().enumerate() {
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
