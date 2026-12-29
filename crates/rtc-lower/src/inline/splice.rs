//! The code of a function in the place of a call of it.

use std::collections::{HashMap, HashSet};

use rtc_ir::cfg::Cfg;
use rtc_ir::{Block, BlockId, Edge, Function, InlinedCall, Inst, Module, Op, Param, Span, Type, Value};

use crate::async_sm::types_of;
use crate::ssa::{index, renumber};
use crate::text::TUPLE;

/// A function while it takes the code of others.
pub(super) struct Splice<'f> {
    pub function: &'f mut Function,
    /// The next number of a value.
    next: u32,
    /// The values that the results of the calls are.
    results: HashMap<Value, Value>,
    changed: bool,
}

/// Where the code of a function goes in the one that calls it.
struct Offsets {
    values: u32,
    blocks: u32,
    /// The number of the call, and how many there were before it.
    call: u32,
}

impl Offsets {
    fn block(&self, block: BlockId) -> BlockId {
        // The first block of the function goes on the one of the call, and nothing goes back to it.
        BlockId(self.blocks + block.0 - 1)
    }

    fn span(&self, span: Span) -> Span {
        Span { call: self.call + span.call, ..span }
    }
}

/// One more than the greatest number of a value of `function`.
pub(crate) fn values_of(function: &Function) -> u32 {
    let params = function.params.iter().chain(function.blocks.iter().flat_map(|block| &block.params));
    let results = function.blocks.iter().flat_map(|block| &block.insts).filter_map(|inst| inst.result);
    params.map(|param| param.value).chain(results).map(|value| value.0 + 1).max().unwrap_or_default()
}

/// The tuples that `function` writes. Whether one is shown as another is known when every function is inlined, and then
/// `array_reads` takes the unwind edge from the writes that never throw.
fn written_tuples(module: &Module, function: &Function) -> HashSet<Value> {
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    let mut written = insts.filter_map(|inst| match inst.op {
        Op::StoreField { object, .. } => Some(object),
        _ => None,
    });
    let Some(first) = written.next() else { return HashSet::new() };
    let types = types_of(module, function);
    let is_tuple = |object: &Value| matches!(types[object.0 as usize], Type::Struct(shape) if module.shapes[shape as usize].name.starts_with(TUPLE));
    [first].into_iter().chain(written).filter(is_tuple).collect()
}

impl<'f> Splice<'f> {
    pub fn new(function: &'f mut Function) -> Self {
        Self { next: values_of(function), function, results: HashMap::new(), changed: false }
    }

    /// Puts the code of `callee` in the place of the call at `at`, a block and a position, which gives it `args`. Gives
    /// where the code after the call is now; none when the function never returns.
    pub fn call(
        &mut self,
        (block, position): (usize, usize),
        callee: Function,
        args: &[Value],
        module: &Module,
    ) -> Option<(usize, usize)> {
        self.changed = true;
        let mut after = self.function.blocks[block].insts.split_off(position);
        let call = after.remove(0);
        let offsets = Offsets {
            values: self.next,
            blocks: index(self.function.blocks.len()),
            call: index(self.function.inlined.len() + 1),
        };
        self.next += values_of(&callee);
        let tuples = call.unwind.as_ref().map(|_| written_tuples(module, &callee)).unwrap_or_default();
        let params: HashMap<Value, Value> =
            callee.params.iter().map(|param| param.value).zip(args.iter().copied()).collect();
        let value = |value: Value| params.get(&value).copied().unwrap_or(Value(offsets.values + value.0));
        self.origins(&callee, &call, &offsets);
        for local in callee.locals {
            let local = rtc_ir::Local { value: value(local.value), call: offsets.call + local.call, ..local };
            self.function.locals.push(local);
        }
        let mut returns = Vec::new();
        for (number, data) in callee.blocks.into_iter().enumerate() {
            let target = if number == 0 {
                block
            } else {
                let params = data.params.into_iter().map(|param| Param { value: value(param.value), ..param });
                self.function.blocks.push(Block { params: params.collect(), insts: Vec::new() });
                self.function.blocks.len() - 1
            };
            for mut inst in data.insts {
                // A tuple shown as one of wider elements has no room for every value of them.
                let is_checked = matches!(&inst.op, Op::StoreField { object, .. } if tuples.contains(object));
                inst.map_uses(&value);
                inst.result = inst.result.map(value);
                inst.span = offsets.span(inst.span);
                for edge in inst.all_edges_mut() {
                    edge.block = offsets.block(edge.block);
                }
                // An error that the function does not catch goes where one of the call did.
                if inst.unwind.is_none() && (is_checked || module.can_throw(&inst)) {
                    inst.unwind.clone_from(&call.unwind);
                }
                if matches!(inst.op, Op::Return(_)) {
                    returns.push(target);
                }
                self.function.blocks[target].insts.push(inst);
            }
        }
        self.go_on(&returns, call.result, &callee.ret, after)
    }

    /// Adds the call to those of the function, and after it those `callee` had.
    fn origins(&mut self, callee: &Function, call: &Inst, offsets: &Offsets) {
        let own = InlinedCall { function: callee.name.clone(), span: callee.span, at: call.span };
        let inner = callee.inlined.iter().map(|inner| InlinedCall { at: offsets.span(inner.at), ..inner.clone() });
        self.function.inlined.extend([own].into_iter().chain(inner));
    }

    /// Continues with the instructions `after` a call where its function returns.
    fn go_on(
        &mut self,
        returns: &[usize],
        result: Option<Value>,
        ty: &Type,
        after: Vec<Inst>,
    ) -> Option<(usize, usize)> {
        let returned = |block: &mut Block| match block.insts.pop() {
            Some(Inst { op: Op::Return(value), span, .. }) => (value, span),
            _ => unreachable!("the block ends in a return"),
        };
        let target = match returns {
            [] => return None,
            [only] => {
                let (value, _) = returned(&mut self.function.blocks[*only]);
                self.results.extend(result.zip(value));
                *only
            }
            several => {
                let next = self.function.blocks.len();
                for block in several {
                    let (value, span) = returned(&mut self.function.blocks[*block]);
                    let args = value.filter(|_| result.is_some()).into_iter().collect();
                    let op = Op::Jump(Edge { block: BlockId(index(next)), args });
                    let jump = Inst { result: None, op, unwind: None, js: None, span };
                    self.function.blocks[*block].insts.push(jump);
                }
                let params = result.map(|value| Param { value, ty: ty.clone() }).into_iter().collect();
                self.function.blocks.push(Block { params, insts: Vec::new() });
                next
            }
        };
        let insts = &mut self.function.blocks[target].insts;
        let position = insts.len();
        insts.extend(after);
        Some((target, position))
    }

    /// Gives the reads of the results of the calls their values; whether something was inlined.
    pub fn finish(self) -> bool {
        replace(self.function, &self.results);
        self.changed
    }
}

/// Replaces the reads of the keys of `values` in `function` by their values, which can be keys too.
pub(super) fn replace(function: &mut Function, values: &HashMap<Value, Value>) {
    if values.is_empty() {
        return;
    }
    let last = |mut value: Value| {
        while let Some(next) = values.get(&value) {
            value = *next;
        }
        value
    };
    for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
        inst.map_uses(&last);
    }
    for local in &mut function.locals {
        local.value = last(local.value);
    }
}

/// Removes the blocks that nothing reaches, the calls without code and the units without a use, and numbers the blocks
/// and the values in the order of the text.
pub(crate) fn tidy(function: &mut Function) {
    let cfg = Cfg::new(function);
    let order = cfg.blocks_in_order();
    let numbers: HashMap<u32, u32> = (0..).zip(&order).map(|(new, old)| (index(*old), new)).collect();
    let mut blocks: Vec<Option<Block>> = std::mem::take(&mut function.blocks).into_iter().map(Some).collect();
    function.blocks = order.iter().filter_map(|block| blocks[*block].take()).collect();
    for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
        for edge in inst.all_edges_mut() {
            edge.block = BlockId(numbers[&edge.block.0]);
        }
    }
    crate::ssa::remove_unused_constants(&mut function.blocks);
    let count = values_of(function) as usize;
    let held = function.locals.iter().map(|local| local.value.0 as usize + 1).max().unwrap_or_default();
    renumber(&mut function.params, &mut function.locals, &mut function.blocks, count.max(held));
}
