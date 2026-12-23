//! How island code computes 64-bit integers (009 FR-017). JavaScript has no such integers: a `number` is exact up to
//! ±2^53, and a `bigint` always but slower. This pass marks each instruction with 64-bit integers with the one the
//! emitter uses: `number` where the ranges of [`ranges`] prove that no value leaves ±2^53, and `bigint` elsewhere.
//!
//! The 64-bit values of an instruction, and those that an edge and its block share, have one representation, so the
//! emitter converts none between them. A value that others can see (a parameter, a result, a field, an element, a
//! binding) is a `bigint`, because the code on the other side is lowered on its own.

mod ranges;

use rtc_ir::inst::{BinaryOp, JsNumber, UnaryOp};
use rtc_ir::{Function, Inst, Module, Op, Program, Type, Value};

use crate::async_sm::types_of;
use ranges::Ranges;

/// The largest whole number with every smaller one.
const MAX_EXACT: i128 = (1 << 53) - 1;

/// Marks the instructions of `program` that have 64-bit integers.
pub fn mark(program: &mut Program) {
    for module in &mut program.modules {
        for index in 0..module.functions.len() {
            let marks = marks(module, &module.functions[index]);
            let insts = module.functions[index].blocks.iter_mut().flat_map(|block| &mut block.insts);
            insts.zip(marks).for_each(|(inst, js)| inst.js = js);
        }
    }
}

/// The mark of each instruction of `function`, in order.
fn marks(module: &Module, function: &Function) -> Vec<Option<JsNumber>> {
    let types = types_of(module, function);
    let is_wide = |value: Value| matches!(types[value.0 as usize], Type::I64 | Type::U64);
    let insts = || function.blocks.iter().flat_map(|block| &block.insts);
    if !(0..types.len()).any(|value| matches!(types[value], Type::I64 | Type::U64)) {
        return insts().map(|_| None).collect();
    }
    let ranges = Ranges::new(function, &types);
    let mut groups = Groups::new(types.len());
    let seen = function.params.iter().map(|param| param.value);
    seen.chain(insts().flat_map(seen_by_others)).for_each(|value| groups.make_big(value));
    for inst in insts() {
        let own = own_values(inst).into_iter().filter(|value| is_wide(*value));
        groups.join_all(own);
        for edge in inst.all_edges() {
            let params = &function.blocks[edge.block.0 as usize].params;
            // The first parameters of the edges of an error and of `suspend` are not among their arguments.
            let given = params.len() - edge.args.len();
            params[..given].iter().for_each(|param| groups.make_big(param.value));
            params[given..].iter().zip(&edge.args).for_each(|(param, arg)| groups.join(param.value, *arg));
        }
    }
    for value in (0..).map(Value).take(types.len()).filter(|value| is_wide(*value)) {
        if !ranges.of(value).is_within(MAX_EXACT) {
            groups.make_big(value);
        }
    }
    let mut mark = |inst: &Inst| {
        let value = own_values(inst).into_iter().find(|value| is_wide(*value))?;
        Some(if groups.is_big(value) { JsNumber::BigInt } else { JsNumber::Number })
    };
    insts().map(&mut mark).collect()
}

/// The values of `inst` that its operation needs in one representation: its result and its operands.
fn own_values(inst: &Inst) -> Vec<Value> {
    inst.result.into_iter().chain(inst.op.operands()).collect()
}

/// The values of `inst` that code lowered on its own reads or gives, and those of an operation on the bits, which a
/// `number` has only for 32 of them.
fn seen_by_others(inst: &Inst) -> Vec<Value> {
    match &inst.op {
        Op::Binary {
            op: BinaryOp::Band | BinaryOp::Bor | BinaryOp::Bxor | BinaryOp::Ishl | BinaryOp::Sshr | BinaryOp::Ushr,
            ..
        }
        | Op::Unary { op: UnaryOp::Bnot | UnaryOp::PromiseValue, .. }
        | Op::StoreField { .. }
        | Op::LoadField { .. }
        | Op::ArrayPush { .. }
        | Op::LoadGlobal(_)
        | Op::StoreGlobal { .. }
        | Op::MakeUnion { .. }
        | Op::UnionPayload { .. }
        | Op::Call { .. }
        | Op::CallIndirect { .. }
        | Op::CallVirtual { .. }
        | Op::Return(_)
        | Op::PromiseResolve { .. } => own_values(inst),
        // The index is not seen, but it goes with the element.
        Op::LoadElem { .. } => inst.result.into_iter().collect(),
        Op::StoreElem { value, .. } => vec![*value],
        _ => Vec::new(),
    }
}

/// The values that have the same representation, and whether it is `bigint`.
struct Groups {
    parents: Vec<usize>,
    big: Vec<bool>,
}

impl Groups {
    fn new(values: usize) -> Self {
        Self { parents: (0..values).collect(), big: vec![false; values] }
    }

    fn root(&mut self, value: Value) -> usize {
        let mut at = value.0 as usize;
        while self.parents[at] != at {
            self.parents[at] = self.parents[self.parents[at]];
            at = self.parents[at];
        }
        at
    }

    fn join(&mut self, a: Value, b: Value) {
        let (a, b) = (self.root(a), self.root(b));
        self.parents[a] = b;
        self.big[b] |= self.big[a];
    }

    fn join_all(&mut self, values: impl IntoIterator<Item = Value>) {
        let mut values = values.into_iter();
        if let Some(first) = values.next() {
            values.for_each(|value| self.join(first, value));
        }
    }

    fn make_big(&mut self, value: Value) {
        let root = self.root(value);
        self.big[root] = true;
    }

    fn is_big(&mut self, value: Value) -> bool {
        let root = self.root(value);
        self.big[root]
    }
}
