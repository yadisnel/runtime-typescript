//! The construction of the SSA form of a body: the variables become values, with a block parameter where paths that
//! gave a variable different values meet.
//!
//! A block receives a parameter for each variable that is live at its start and has several predecessors. The
//! parameters whose arguments are all the same value are then removed, which leaves the minimal form for the control
//! flow the lowering produces.

use std::collections::{BTreeMap, BTreeSet};

use rtc_ir::{Block, BlockId, Inst, Local, Op, Param, Value};

use crate::body::{Body, Draft, Item, Var};
use crate::locals::{Named, Origin};

/// The variables with their values.
type Env = BTreeMap<usize, Value>;

/// A count as the number of a value or a block; a function never has 2^32 of them.
pub(crate) fn index(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// A parameter the construction adds: a variable at the start of a block, with the value each edge gives it.
struct Phi {
    var: usize,
    value: Value,
    args: Vec<Value>,
}

struct Construction {
    body: Body,
    /// The value that replaces each one.
    replaced: Vec<Value>,
    phis: Vec<Vec<Phi>>,
    /// The number of edges into each block.
    incoming: Vec<usize>,
    /// The blocks in an order where each one comes after its dominators.
    order: Vec<usize>,
}

/// The parameters, the variables and the blocks of a function.
pub(crate) type Finished = (Vec<Param>, Vec<Local>, Vec<Block>);

/// The parameters of `body`, the values that hold the variables `named`, and its blocks in SSA form.
pub(crate) fn construct(mut body: Body, named: &[Named]) -> Result<Finished, Var> {
    let order = prune(&mut body);
    let live = live_at_start(&body);
    if let Some(var) = live[0].first() {
        return Err(Var(*var));
    }
    let mut incoming = vec![0; body.blocks.len()];
    for edge in body.blocks.iter().flat_map(targets) {
        incoming[edge] += 1;
    }
    let mut phis = Vec::new();
    for (block, live) in live.iter().enumerate() {
        let vars = live.iter().filter(|_| incoming[block] > 1);
        let phi = |&var: &usize| {
            body.types.push(body.vars[var].clone());
            Phi { var, value: Value(index(body.types.len() - 1)), args: Vec::new() }
        };
        phis.push(vars.map(phi).collect());
    }
    let replaced = (0..index(body.types.len())).map(Value).collect();
    let mut construction = Construction { body, replaced, phis, incoming, order };
    construction.rename(&live);
    construction.remove_trivial();
    Ok(construction.finish(named))
}

/// The blocks a draft goes to, one per edge.
fn targets(draft: &Draft) -> Vec<usize> {
    let insts = draft.items.iter().filter_map(|item| if let Item::Inst(inst) = item { Some(inst) } else { None });
    insts.flat_map(Inst::all_edges).map(|e| e.block.0 as usize).collect()
}

/// Drops the blocks no path reaches, and gives the rest in an order where each one comes after its dominators.
fn prune(body: &mut Body) -> Vec<usize> {
    let mut seen = vec![false; body.blocks.len()];
    let mut order = Vec::new();
    let mut stack = vec![(0, targets(&body.blocks[0]))];
    seen[0] = true;
    while let Some((block, next)) = stack.last_mut() {
        if let Some(target) = next.pop() {
            if !std::mem::replace(&mut seen[target], true) {
                stack.push((target, targets(&body.blocks[target])));
            }
        } else {
            order.push(*block);
            stack.pop();
        }
    }
    order.reverse();
    let mut numbers = Vec::new();
    let mut next = 0;
    for reached in &seen {
        numbers.push(next);
        next += usize::from(*reached);
    }
    let blocks = std::mem::take(&mut body.blocks);
    body.blocks = blocks.into_iter().zip(&seen).filter(|(_, seen)| **seen).map(|(block, _)| block).collect();
    for item in body.blocks.iter_mut().flat_map(|b| &mut b.items) {
        if let Item::Inst(inst) = item {
            for edge in inst.all_edges_mut() {
                edge.block = BlockId(index(numbers[edge.block.0 as usize]));
            }
        }
    }
    order.into_iter().map(|b| numbers[b]).collect()
}

/// The variables each block reads, or lets a later block read, before it gives them a value.
fn live_at_start(body: &Body) -> Vec<BTreeSet<usize>> {
    let mut live: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); body.blocks.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for block in (0..body.blocks.len()).rev() {
            let mut now = BTreeSet::new();
            for item in body.blocks[block].items.iter().rev() {
                match item {
                    Item::Inst(inst) => {
                        for edge in inst.all_edges() {
                            now.extend(live[edge.block.0 as usize].iter().copied());
                        }
                    }
                    Item::Set { var, .. } => {
                        now.remove(&var.0);
                    }
                    Item::Get { var, .. } => {
                        now.insert(var.0);
                    }
                }
            }
            if now != live[block] {
                live[block] = now;
                changed = true;
            }
        }
    }
    live
}

impl Construction {
    /// The value that stands for `value` in the end.
    fn resolve(&self, mut value: Value) -> Value {
        while self.replaced[value.0 as usize] != value {
            value = self.replaced[value.0 as usize];
        }
        value
    }

    /// Walks the blocks with the value of each variable, and gives the parameters their arguments.
    fn rename(&mut self, live: &[BTreeSet<usize>]) {
        let mut starts: Vec<Env> = vec![Env::new(); live.len()];
        for block in self.order.clone() {
            let mut env = std::mem::take(&mut starts[block]);
            env.extend(self.phis[block].iter().map(|phi| (phi.var, phi.value)));
            let items = std::mem::take(&mut self.body.blocks[block].items);
            for item in &items {
                match item {
                    Item::Set { var, value } => {
                        env.insert(var.0, self.resolve(*value));
                    }
                    Item::Get { var, value } => self.replaced[value.0 as usize] = env[&var.0],
                    Item::Inst(inst) => {
                        for target in inst.all_edges().iter().map(|e| e.block.0 as usize) {
                            if self.incoming[target] == 1 {
                                starts[target] = live[target].iter().map(|var| (*var, env[var])).collect();
                            }
                            for phi in &mut self.phis[target] {
                                phi.args.push(env[&phi.var]);
                            }
                        }
                    }
                }
            }
            self.body.blocks[block].items = items;
        }
    }

    /// Removes the parameters that always take one value.
    fn remove_trivial(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            for block in 0..self.phis.len() {
                let phis = std::mem::take(&mut self.phis[block]);
                for phi in phis {
                    let args: BTreeSet<Value> =
                        phi.args.iter().map(|a| self.resolve(*a)).filter(|a| *a != phi.value).collect();
                    match args.first() {
                        Some(only) if args.len() == 1 => {
                            self.replaced[phi.value.0 as usize] = *only;
                            changed = true;
                        }
                        _ => self.phis[block].push(phi),
                    }
                }
            }
        }
    }

    /// The values that each variable of `named` takes, by the numbers they have before the last ones.
    fn holders(&self, named: &[Named]) -> Vec<Local> {
        let mut values: BTreeMap<usize, BTreeSet<Value>> = BTreeMap::new();
        for item in self.body.blocks.iter().flat_map(|block| &block.items) {
            if let Item::Set { var, value } = item {
                values.entry(var.0).or_default().insert(self.resolve(*value));
            }
        }
        for phi in self.phis.iter().flatten() {
            values.entry(phi.var).or_default().insert(phi.value);
        }
        let mut out = Vec::new();
        for Named { name, origin, path, call } in named {
            let holders = match origin {
                Origin::Var(var) => values.get(&var.0).cloned().unwrap_or_default(),
                Origin::Value(value) => BTreeSet::from([self.resolve(*value)]),
            };
            let holding = |value| Local { name: name.clone(), value, path: path.clone(), call: *call };
            out.extend(holders.into_iter().map(holding));
        }
        out
    }

    /// The final blocks, with the values numbered in the order of the text.
    fn finish(mut self, named: &[Named]) -> Finished {
        let mut locals = self.holders(named);
        let drafts = std::mem::take(&mut self.body.blocks);
        // The edges into each block were given their arguments in the order of the walk; follow it again.
        let mut taken: BTreeMap<Value, usize> = BTreeMap::new();
        let mut blocks: Vec<Block> = Vec::new();
        for draft in drafts {
            let insts =
                draft.items.into_iter().filter_map(|i| if let Item::Inst(inst) = i { Some(inst) } else { None });
            blocks.push(Block { params: draft.params, insts: insts.collect() });
        }
        for &block in &self.order {
            for inst in &mut blocks[block].insts {
                inst.map_uses(&|v| self.resolve(v));
                for edge in inst.all_edges_mut() {
                    for phi in &self.phis[edge.block.0 as usize] {
                        let next = taken.entry(phi.value).or_default();
                        edge.args.push(self.resolve(phi.args[*next]));
                        *next += 1;
                    }
                }
            }
        }
        for (block, phis) in blocks.iter_mut().zip(&self.phis) {
            let params = phis.iter().map(|p| Param { value: p.value, ty: self.body.vars[p.var].clone() });
            block.params.extend(params);
        }
        remove_unused_constants(&mut blocks);
        let mut params = std::mem::take(&mut self.body.params);
        renumber(&mut params, &mut locals, &mut blocks, self.body.types.len());
        (params, locals, blocks)
    }
}

/// Drops the constants nothing reads: `null` and `undefined`, the value of an expression whose value does not matter, and
/// the texts that are part of a longer one.
pub(crate) fn remove_unused_constants(blocks: &mut [Block]) {
    let is_constant = |inst: &Inst| matches!(inst.op, Op::Null | Op::Undefined | Op::Strconst(_));
    let mut unused: BTreeSet<Value> = BTreeSet::new();
    unused.extend(blocks.iter().flat_map(|b| &b.insts).filter(|inst| is_constant(inst)).filter_map(|inst| inst.result));
    for inst in blocks.iter().flat_map(|b| &b.insts) {
        inst.each_use(|value| {
            unused.remove(&value);
        });
    }
    for block in blocks {
        block.insts.retain(|inst| !is_constant(inst) || inst.result.is_some_and(|value| !unused.contains(&value)));
    }
}

/// Numbers the values in the order their definitions are written, and drops the variables of those without one.
pub(crate) fn renumber(params: &mut [Param], locals: &mut Vec<Local>, blocks: &mut [Block], count: usize) {
    let mut numbers = vec![None; count];
    let mut next = 0;
    let mut define = |value: &mut Value| {
        numbers[value.0 as usize] = Some(Value(next));
        *value = Value(next);
        next += 1;
    };
    for param in params.iter_mut() {
        define(&mut param.value);
    }
    for block in blocks.iter_mut() {
        block.params.iter_mut().for_each(|p| define(&mut p.value));
        block.insts.iter_mut().filter_map(|i| i.result.as_mut()).for_each(&mut define);
    }
    for inst in blocks.iter_mut().flat_map(|b| &mut b.insts) {
        inst.map_uses(&|v| numbers[v.0 as usize].unwrap_or(v));
    }
    locals.retain_mut(|local| {
        let number = numbers[local.value.0 as usize];
        local.value = number.unwrap_or(local.value);
        number.is_some()
    });
}
