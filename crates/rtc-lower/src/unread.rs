//! What nothing reads: the calls that only make values and whose value goes nowhere, and what an object that a function
//! makes holds in the fields that nobody asks for. When a caller reads some fields alone of what a function gives, as
//! `i32.tryParse(text).isErr()` reads none of the error, it calls a version of the function that does not make the rest.
//!
//! An allocation gives its fields zeroed, so an object without one of the writes is still one for the collector.
//!
//! It runs after `inline.rs` and before `frames.rs`, only for a release build: a debugger shows every value.

use std::collections::{BTreeMap, HashMap, HashSet};

use rtc_ir::{Declaration, Function, Inst, Module, Op, Param, Program, Value};

use crate::inline::tidy;

mod effects;
mod sweep;
mod values;

use effects::Effects;
use sweep::{Fields, Kept, Place, sweep};

/// What the name of a version ends in, before the fields that its callers read.
const BRIEF: &str = ".@brief";
/// The most instructions of a function that has versions.
const MAX_SIZE: usize = 500;
/// How many functions with versions may call one another.
const MAX_DEPTH: usize = 8;

/// A version of a function: its name and the fields that its callers read.
type Key = (String, Fields);

/// The functions of a program that change, each with its module and its position there, and the new ones.
#[derive(Default)]
struct Changes {
    functions: Vec<(usize, usize, Function)>,
    versions: Vec<(usize, Function)>,
}

/// Removes from `program` what nothing reads.
pub fn run(program: &mut Program) {
    let changes = changes(program);
    for (module, at, function) in changes.functions {
        program.modules[module].functions[at] = function;
    }
    for (module, function) in changes.versions {
        program.modules[module].functions.push(function);
    }
    declare(program);
}

fn changes(program: &Program) -> Changes {
    let mut pass = Pass { program, effects: Effects::new(program), made: BTreeMap::new(), whole: HashMap::new() };
    let mut out = Changes::default();
    for (module, data) in program.modules.iter().enumerate() {
        for (at, function) in data.functions.iter().enumerate() {
            out.functions.extend(pass.function(data, function).map(|function| (module, at, function)));
        }
    }
    out.versions = pass.made.into_values().flatten().collect();
    out
}

/// Declares in each module the versions that it calls and does not have.
fn declare(program: &mut Program) {
    for module in &mut program.modules {
        let own: HashSet<&str> = module.functions.iter().map(|function| &*function.name).collect();
        let known: HashSet<&str> = module.declarations.iter().map(|declaration| &*declaration.name).collect();
        let mut missing: BTreeMap<String, String> = BTreeMap::new();
        for inst in module.functions.iter().flat_map(|function| &function.blocks).flat_map(|block| &block.insts) {
            if let Op::Call { function, .. } = &inst.op
                && !own.contains(&**function)
                && !known.contains(&**function)
                && let Some((whole, _)) = function.rsplit_once(BRIEF)
            {
                missing.insert(function.clone(), whole.to_owned());
            }
        }
        let signatures = missing
            .into_iter()
            .filter_map(|(name, whole)| Some(Declaration { name, signature: module.signature_of(&whole)? }));
        let signatures: Vec<Declaration> = signatures.collect();
        module.declarations.extend(signatures);
    }
}

struct Pass<'p> {
    program: &'p Program,
    effects: Effects<'p>,
    /// The versions that were asked for, each with its module; none for one that would be the function itself, and for one
    /// that is being made.
    made: BTreeMap<Key, Option<(usize, Function)>>,
    /// What stays of each function when its caller reads all that it gives.
    whole: HashMap<String, usize>,
}

impl<'p> Pass<'p> {
    /// `function`, of `module`, without what nothing reads; none when it stays as it is.
    fn function(&mut self, module: &Module, function: &Function) -> Option<Function> {
        if function.suspends.is_some() || !may_have_unread(function) {
            return None;
        }
        let kept = sweep(&mut self.effects, module, function, Fields::ALL);
        let calls = self.versions(function, &kept, 0);
        if calls.is_empty() && !loses_something(function, &kept) {
            return None;
        }
        Some(without(function, &kept, &calls))
    }

    /// The names of the versions that the calls of `function` go to.
    fn versions(&mut self, function: &Function, kept: &Kept, depth: usize) -> BTreeMap<Place, String> {
        let mut out = BTreeMap::new();
        for (place, fields) in &kept.asked {
            if let Op::Call { function: called, .. } = &function.blocks[place.0].insts[place.1].op
                && let Some(name) = self.version(called, *fields, depth)
            {
                out.insert(*place, name);
            }
        }
        out
    }

    /// The name of the version of the function `name` whose callers read `fields` of what it gives; none when it would be
    /// the function itself.
    fn version(&mut self, name: &str, fields: Fields, depth: usize) -> Option<String> {
        let key = (name.to_owned(), fields);
        let version = format!("{name}{BRIEF}@{}", fields.0 + 1);
        if let Some(known) = self.made.get(&key) {
            return known.is_some().then_some(version);
        }
        let (at, function) = self.effects.function(name)?;
        let is_long = function.blocks.iter().map(|block| block.insts.len()).sum::<usize>() > MAX_SIZE;
        if depth == MAX_DEPTH || is_long || function.suspends.is_some() || !gives_objects(function) {
            return None;
        }
        self.made.insert(key.clone(), None);
        let module: &'p Module = &self.program.modules[at];
        let kept = sweep(&mut self.effects, module, function, fields);
        let calls = self.versions(function, &kept, depth + 1);
        if calls.is_empty() && kept.size >= self.size_of_whole(module, function) {
            return None;
        }
        let made = Function { name: version.clone(), ..without(function, &kept, &calls) };
        self.made.insert(key, Some((at, made)));
        Some(version)
    }

    fn size_of_whole(&mut self, module: &Module, function: &Function) -> usize {
        if let Some(size) = self.whole.get(&function.name) {
            return *size;
        }
        let size = sweep(&mut self.effects, module, function, Fields::ALL).size;
        self.whole.insert(function.name.clone(), size);
        size
    }
}

/// Whether what `function` gives may be an object with a shape.
fn gives_objects(function: &Function) -> bool {
    crate::frames::may_be_object(&function.ret)
}

/// Whether `function` makes an object or calls something.
fn may_have_unread(function: &Function) -> bool {
    let mut insts = function.blocks.iter().flat_map(|block| &block.insts);
    insts.any(|inst| matches!(inst.op, Op::Alloc { .. } | Op::Call { .. } | Op::CallRuntime { .. }))
}

/// Whether a call, an allocation or a write of `function` goes. The code generator leaves the other values out itself.
fn loses_something(function: &Function, kept: &Kept) -> bool {
    let is_counted =
        |op: &Op| matches!(op, Op::Alloc { .. } | Op::Call { .. } | Op::CallRuntime { .. } | Op::StoreField { .. });
    let mut insts = function.blocks.iter().zip(&kept.stays).flat_map(|(block, stays)| block.insts.iter().zip(stays));
    insts.any(|(inst, stays)| !stays && is_counted(&inst.op))
}

/// `function` with what `kept` says, whose calls at the places of `calls` go to the functions there.
fn without(function: &Function, kept: &Kept, calls: &BTreeMap<Place, String>) -> Function {
    let mut out = function.clone();
    // The parameters of each block that something reads, and those that the edges themselves fill.
    let mut filled: Vec<usize> = out.blocks.iter().map(|block| block.params.len()).collect();
    for edge in out.blocks.iter().flat_map(|block| &block.insts).flat_map(Inst::all_edges) {
        let block = edge.block.0 as usize;
        filled[block] = filled[block].min(out.blocks[block].params.len() - edge.args.len());
    }
    let stays = |block: usize, at: usize, param: &Param| at < filled[block] || *kept.live.of(param.value);
    let params: Vec<Vec<bool>> = out
        .blocks
        .iter()
        .enumerate()
        .map(|(block, data)| data.params.iter().enumerate().map(|(at, param)| stays(block, at, param)).collect())
        .collect();
    for (block, data) in out.blocks.iter_mut().enumerate() {
        let mut stay = params[block].iter();
        data.params.retain(|_| stay.next().is_some_and(|stays| *stays));
        let insts = std::mem::take(&mut data.insts);
        for (at, mut inst) in insts.into_iter().enumerate().filter(|(at, _)| kept.stays[block][*at]) {
            if let (Op::Call { function, .. }, Some(name)) = (&mut inst.op, calls.get(&(block, at))) {
                function.clone_from(name);
            }
            for edge in inst.all_edges_mut() {
                let params = &params[edge.block.0 as usize];
                let mut stay = params[params.len() - edge.args.len()..].iter();
                edge.args.retain(|_| stay.next().is_some_and(|stays| *stays));
            }
            data.insts.push(inst);
        }
    }
    let known = values(&out);
    out.locals.retain(|local| known.contains(&local.value));
    tidy(&mut out);
    out
}

/// The values that `function` defines.
fn values(function: &Function) -> HashSet<Value> {
    let params = function.params.iter().chain(function.blocks.iter().flat_map(|block| &block.params));
    let results = function.blocks.iter().flat_map(|block| &block.insts).filter_map(|inst| inst.result);
    params.map(|param| param.value).chain(results).collect()
}
