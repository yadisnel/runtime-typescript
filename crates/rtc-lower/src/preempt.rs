//! Preemption points: a loop polls the flag of the reactor on each turn, and so does each call of a
//! recursion, so no code runs for long without a poll. A function without loops that does not call itself ends by
//! itself and has no poll.
//!
//! Another request may run at a poll, so the code of the standard library has one only where it runs code of the program,
//! which could do the same: a map that packs its entries or a list that moves its elements is never seen halfway.

use std::cell::OnceCell;
use std::collections::HashMap;

use rtc_analysis::graph::recursive;
use rtc_analysis::parallel::{Here, Workers, in_parallel_by_size};
use rtc_ir::{Block, Function, Inst, Module, Op, Program, is_of_library};

/// The structures that compare their keys with functions of the program, also while they move their entries.
const STRUCTURES: &str = "rt:collections/";

/// Adds the preemption points to every function of `program`.
pub fn add(program: &mut Program) {
    add_with(program, &Here);
}

/// [`add`] with `workers`. The result does not depend on them.
pub fn add_with(program: &mut Program, workers: &dyn Workers) {
    let recursive = recursive_functions(program);
    let modules = &program.modules;
    let firsts: Vec<usize> =
        modules.iter().scan(0, |next, module| Some(std::mem::replace(next, *next + module.functions.len()))).collect();
    let sizes: Vec<usize> = modules.iter().map(Module::size).collect();
    let places = in_parallel_by_size(workers, &sizes, |at| {
        let functions = modules[at].functions.iter().zip(&recursive[firsts[at]..]);
        functions.map(|(function, recursive)| places(function, &modules[at].files, *recursive)).collect::<Vec<_>>()
    });
    let functions = program.modules.iter_mut().flat_map(|module| &mut module.functions);
    for (function, places) in functions.zip(places.into_iter().flatten()) {
        // From the last one, so that each place is still where it was found.
        for (block, position) in places.into_iter().rev() {
            let insts = &mut function.blocks[block].insts;
            let span = insts.get(position).map_or(function.span, |i| i.span);
            insts.insert(position, Inst { result: None, op: Op::PreemptCheck, unwind: None, span });
        }
    }
}

/// The places of the preemption points of `function`, in order: each is a block and a position in it.
fn places(function: &Function, files: &[String], is_recursive: bool) -> Vec<(usize, usize)> {
    let before = OnceCell::new();
    let is_stop = |back: &Back| may_stop(function, files, back, before.get_or_init(|| predecessors(function)));
    let mut places: Vec<(usize, usize)> = backs(function).into_iter().filter(is_stop).map(|back| back.place).collect();
    if is_recursive && !is_of_library(files, function.span) {
        places.push((0, 0));
    }
    places.sort_unstable();
    places.dedup();
    places
}

/// The jumps that go back, with a place for the poll of each one: before the jump that goes back, or at the start of the
/// loop when an error is what goes back.
fn backs(function: &Function) -> Vec<Back> {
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
            State::Open if at == 0 && function.blocks[block].insts.len() > 1 => {
                out.push(Back { last: block, first: target, place: (target, 0) });
            }
            State::Open => out.push(Back { last: block, first: target, place: (block, at) }),
            State::Done => {}
        }
    }
    out
}

/// A jump that goes back.
struct Back {
    /// The block that it leaves, and the first one of its loop.
    last: usize,
    first: usize,
    /// The block and the position of its poll.
    place: (usize, usize),
}

/// Whether another request may run each time that `back` starts its loop again.
fn may_stop(function: &Function, files: &[String], back: &Back, before: &[Vec<usize>]) -> bool {
    let Some(jump) = function.blocks[back.last].insts.last() else { return true };
    if !is_of_library(files, jump.span) {
        return true;
    }
    let is_structure = files[jump.span.file as usize].starts_with(STRUCTURES);
    !is_structure && loop_of(back, before).into_iter().any(|block| runs_program(&function.blocks[block], files))
}

/// Whether `block` has code of the program, or a call that may reach it.
fn runs_program(block: &Block, files: &[String]) -> bool {
    block.insts.iter().any(|inst| {
        matches!(inst.op, Op::CallIndirect { .. } | Op::CallVirtual { .. }) || !is_of_library(files, inst.span)
    })
}

/// The blocks that go to each block of `function`.
fn predecessors(function: &Function) -> Vec<Vec<usize>> {
    let mut before = vec![Vec::new(); function.blocks.len()];
    for (from, block) in function.blocks.iter().enumerate() {
        for edge in block.insts.iter().flat_map(|inst| inst.op.edges().into_iter().chain(&inst.unwind)) {
            before[edge.block.0 as usize].push(from);
        }
    }
    before
}

/// The blocks of the loop of `back`, without those of the loops around it. `before` has the blocks that go to each one.
fn loop_of(back: &Back, before: &[Vec<usize>]) -> Vec<usize> {
    let mut seen = vec![false; before.len()];
    seen[back.first] = true;
    let mut blocks = vec![back.first];
    let mut pending = vec![back.last];
    while let Some(block) = pending.pop() {
        if !std::mem::replace(&mut seen[block], true) {
            blocks.push(block);
            pending.extend(&before[block]);
        }
    }
    blocks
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
    let mut recursive = recursive(&calls);
    recursive.truncate(unknown);
    recursive
}
