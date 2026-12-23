//! The range of each integer of a function: the values it can take in any run. A parameter of a block takes those of
//! the edges that go to it, and a block that a comparison leads to knows what the comparison says.

use rtc_ir::inst::{ConvertOp, IntCond, IntOp, UnaryOp};
use rtc_ir::{Function, Inst, Op, Type, Value};

/// The rounds in which a range grows by what the program says; from there on it grows to a limit, so the rounds end.
const EXACT_ROUNDS: usize = 3;
/// The rounds that take back what growing to a limit added.
const NARROWING_ROUNDS: usize = 3;
/// How many comparisons before a block are looked at.
const MAX_FACTS: usize = 32;
/// The most bytes of a string, and more than the units it has.
const MAX_LENGTH: i128 = u32::MAX as i128;

/// The integers from `low` to `high`; none when `low` is above `high`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Range {
    low: i128,
    high: i128,
}

impl Range {
    const NONE: Range = Range { low: i128::MAX, high: i128::MIN };

    const fn new(low: i128, high: i128) -> Self {
        Self { low, high }
    }

    /// Every value of an integer type.
    fn full(ty: &Type) -> Self {
        let bits = ty.int_bits().unwrap_or(64);
        if matches!(ty, Type::I1 | Type::U32 | Type::U64) {
            Self::new(0, (1 << bits) - 1)
        } else {
            Self::new(-(1 << (bits - 1)), (1 << (bits - 1)) - 1)
        }
    }

    const fn is_none(self) -> bool {
        self.low > self.high
    }

    /// Whether no value is further from 0 than `limit`.
    pub(super) const fn is_within(self, limit: i128) -> bool {
        self.is_none() || (self.low >= -limit && self.high <= limit)
    }

    fn holds(self, other: Self) -> bool {
        other.is_none() || (self.low <= other.low && other.high <= self.high)
    }

    fn or(self, other: Self) -> Self {
        Self::new(self.low.min(other.low), self.high.max(other.high))
    }

    fn and(self, other: Self) -> Self {
        let both = Self::new(self.low.max(other.low), self.high.min(other.high));
        if both.is_none() { Self::NONE } else { both }
    }

    /// The furthest from 0 it reaches.
    fn reach(self) -> i128 {
        self.low.abs().max(self.high.abs())
    }
}

/// What a comparison says of a value: `value cond other`.
#[derive(Clone, Copy)]
struct Fact {
    value: Value,
    cond: IntCond,
    other: Value,
}

/// The ranges of the values of a function.
pub(super) struct Ranges<'f> {
    types: &'f [Type],
    /// The range of each value, by its number.
    known: Vec<Range>,
    /// The block that leads to each one that a single edge goes to, and what that edge says.
    before: Vec<Option<(usize, Vec<Fact>)>>,
}

impl<'f> Ranges<'f> {
    pub(super) fn new(function: &'f Function, types: &'f [Type]) -> Self {
        let mut out = Self { types, known: vec![Range::NONE; types.len()], before: leading(function) };
        for param in &function.params {
            out.known[param.value.0 as usize] = Range::full(&param.ty);
        }
        let mut round = 0;
        while out.grow(function, round >= EXACT_ROUNDS) {
            round += 1;
        }
        for _ in 0..NARROWING_ROUNDS {
            out.narrow(function);
        }
        out
    }

    pub(super) fn of(&self, value: Value) -> Range {
        self.known[value.0 as usize]
    }

    /// Adds to each range what one round gives, and says whether any changed.
    fn grow(&mut self, function: &Function, to_limit: bool) -> bool {
        let mut changed = false;
        for (value, found) in self.round(function) {
            let (old, ty) = (self.of(value), &self.types[value.0 as usize]);
            if old.holds(found) {
                continue;
            }
            let mut new = old.or(found);
            if to_limit && !old.is_none() {
                let full = Range::full(ty);
                new = Range::new(
                    if new.low < old.low { full.low } else { new.low },
                    if new.high > old.high { full.high } else { new.high },
                );
            }
            self.known[value.0 as usize] = new;
            changed = true;
        }
        changed
    }

    /// Leaves in each range only what one more round gives. A round over ranges that hold every run gives others that
    /// hold them too.
    fn narrow(&mut self, function: &Function) {
        for (value, found) in self.round(function) {
            self.known[value.0 as usize] = self.of(value).and(found);
        }
    }

    /// The range that the ranges of now give to each value.
    fn round(&self, function: &Function) -> Vec<(Value, Range)> {
        let mut out: Vec<(Value, Range)> = Vec::new();
        let mut params = vec![Range::NONE; self.types.len()];
        for (number, block) in function.blocks.iter().enumerate() {
            for inst in &block.insts {
                if let Some(result) = inst.result.filter(|v| self.is_integer(*v)) {
                    out.push((result, self.result(number, inst, &self.types[result.0 as usize])));
                }
                for edge in inst.all_edges() {
                    let to = &function.blocks[edge.block.0 as usize].params;
                    let given = to.len() - edge.args.len();
                    for param in &to[..given] {
                        params[param.value.0 as usize] = Range::full(&param.ty);
                    }
                    for (param, arg) in to[given..].iter().zip(&edge.args) {
                        let range = &mut params[param.value.0 as usize];
                        *range = range.or(self.passed(number, inst, edge, *arg));
                    }
                }
            }
        }
        let of_blocks = function.blocks.iter().flat_map(|block| &block.params);
        let of_blocks = of_blocks.map(|param| param.value).filter(|value| self.is_integer(*value));
        out.extend(of_blocks.map(|value| (value, params[value.0 as usize])));
        out
    }

    fn is_integer(&self, value: Value) -> bool {
        self.types[value.0 as usize].int_bits().is_some()
    }

    /// The range of `arg` when `edge`, one of those of `inst`, takes it from `block`.
    fn passed(&self, block: usize, inst: &Inst, edge: &rtc_ir::Edge, arg: Value) -> Range {
        if !self.is_integer(arg) {
            return Range::NONE;
        }
        // The edge may be the only one to its block, and then it says more than the block it leaves.
        let to = edge.block.0 as usize;
        let is_only = inst.unwind.as_ref() != Some(edge) && self.before[to].is_some();
        self.at(if is_only { to } else { block }, arg)
    }

    /// The range of `value` in `block`, with what the comparisons that lead there say.
    fn at(&self, block: usize, value: Value) -> Range {
        let mut range = self.of(value);
        let mut block = block;
        for _ in 0..MAX_FACTS {
            let Some((from, facts)) = &self.before[block] else { break };
            for fact in facts.iter().filter(|fact| fact.value == value) {
                range = said(range, fact.cond, self.of(fact.other));
            }
            block = *from;
        }
        range
    }

    /// The range of the result of `inst`, of type `ty`.
    fn result(&self, block: usize, inst: &Inst, ty: &Type) -> Range {
        let full = Range::full(ty);
        let at = |value: Value| self.at(block, value);
        let found =
            match &inst.op {
                Op::Iconst { value, .. } if *ty == Type::U64 => {
                    let value = i128::from(value.cast_unsigned());
                    Range::new(value, value)
                }
                Op::Iconst { value, .. } => Range::new(i128::from(*value), i128::from(*value)),
                // Without a sign, a negative integer is another one.
                Op::Int { unsigned: true, args: [a, b], .. } if at(*a).low < 0 || at(*b).low < 0 => full,
                Op::Int { op, args: [a, b], .. } => arithmetic(*op, at(*a), at(*b)),
                Op::Convert {
                    op: ConvertOp::Sext | ConvertOp::Uext | ConvertOp::Trunc | ConvertOp::Cast, arg, ..
                } if self.is_integer(*arg) => match at(*arg) {
                    // Zeros in front of a negative integer make another one.
                    range if matches!(inst.op, Op::Convert { op: ConvertOp::Uext, .. }) && range.low < 0 => full,
                    range => range,
                },
                Op::Unary { op: UnaryOp::ArrayLen, .. } => Range::new(0, MAX_LENGTH),
                Op::CallRuntime { function, .. } if function == "rt_string_length" => Range::new(0, MAX_LENGTH),
                _ => full,
            };
        // A result that does not fit throws or keeps its low bits.
        if full.holds(found) { found } else { full }
    }
}

/// The range of `a op b`; that of a type holds what it gives when it does not fit.
fn arithmetic(op: IntOp, a: Range, b: Range) -> Range {
    if a.is_none() || b.is_none() {
        return Range::NONE;
    }
    match op {
        IntOp::Add => Range::new(a.low + b.low, a.high + b.high),
        IntOp::Sub => Range::new(a.low - b.high, a.high - b.low),
        IntOp::Mul => {
            // Two integers of 64 bits: only 2^64 by 2^64 is out of the type of these, and it is far out of any limit.
            let all = [(a.low, b.low), (a.low, b.high), (a.high, b.low), (a.high, b.high)];
            let all = all.map(|(x, y)| x.saturating_mul(y));
            all.into_iter().fold(Range::NONE, |range, x| range.or(Range::new(x, x)))
        }
        // Neither gives more than the dividend, and a remainder has its sign.
        IntOp::Div if a.low >= 0 && b.low >= 0 => Range::new(0, a.high),
        IntOp::Div => Range::new(-a.reach(), a.reach()),
        IntOp::Rem => {
            let most = a.reach().min((b.reach() - 1).max(0));
            Range::new(if a.low < 0 { -most } else { 0 }, if a.high > 0 { most } else { 0 })
        }
    }
}

/// The values of `range` for which `value cond other` holds for some of `other`.
fn said(range: Range, cond: IntCond, other: Range) -> Range {
    if range.is_none() || other.is_none() {
        return range;
    }
    let below = |high: i128| range.and(Range::new(i128::MIN, high));
    let above = |low: i128| range.and(Range::new(low, i128::MAX));
    // Without a sign, and for a value that may be read as another, only what a small limit says is taken.
    let small = other.low >= 0 && range.low >= 0;
    match cond {
        IntCond::Eq => range.and(other),
        IntCond::Slt => below(other.high - 1),
        IntCond::Sle => below(other.high),
        IntCond::Sgt => above(other.low + 1),
        IntCond::Sge => above(other.low),
        IntCond::Ult if small => below(other.high - 1),
        IntCond::Ule if small => below(other.high),
        IntCond::Ugt if small => above(other.low + 1),
        IntCond::Uge if small => above(other.low),
        _ => range,
    }
}

/// The condition that holds when `cond` does not.
const fn negated(cond: IntCond) -> IntCond {
    match cond {
        IntCond::Eq => IntCond::Ne,
        IntCond::Ne => IntCond::Eq,
        IntCond::Slt => IntCond::Sge,
        IntCond::Sle => IntCond::Sgt,
        IntCond::Sgt => IntCond::Sle,
        IntCond::Sge => IntCond::Slt,
        IntCond::Ult => IntCond::Uge,
        IntCond::Ule => IntCond::Ugt,
        IntCond::Ugt => IntCond::Ule,
        IntCond::Uge => IntCond::Ult,
    }
}

/// The condition of `b cond a` that says the same as `a cond b`.
const fn turned(cond: IntCond) -> IntCond {
    match cond {
        IntCond::Slt => IntCond::Sgt,
        IntCond::Sle => IntCond::Sge,
        IntCond::Sgt => IntCond::Slt,
        IntCond::Sge => IntCond::Sle,
        IntCond::Ult => IntCond::Ugt,
        IntCond::Ule => IntCond::Uge,
        IntCond::Ugt => IntCond::Ult,
        IntCond::Uge => IntCond::Ule,
        same => same,
    }
}

/// For each block that a single edge goes to, the block it leaves and what it says.
fn leading(function: &Function) -> Vec<Option<(usize, Vec<Fact>)>> {
    let insts = || function.blocks.iter().flat_map(|block| &block.insts);
    let compared = |cond: Value, holds: bool| -> Vec<Fact> {
        let inst = insts().find(|inst| inst.result == Some(cond));
        let Some(Op::Icmp { cond, args: [a, b] }) = inst.map(|inst| &inst.op) else { return Vec::new() };
        let cond = if holds { *cond } else { negated(*cond) };
        vec![Fact { value: *a, cond, other: *b }, Fact { value: *b, cond: turned(cond), other: *a }]
    };
    let mut edges = vec![0; function.blocks.len()];
    // The entry has one more, the call.
    edges[0] = 1;
    let mut out = vec![None; function.blocks.len()];
    for (number, block) in function.blocks.iter().enumerate() {
        for inst in &block.insts {
            for edge in inst.all_edges() {
                let to = edge.block.0 as usize;
                edges[to] += 1;
                let facts = match &inst.op {
                    Op::Branch { cond, then, .. } => compared(*cond, std::ptr::eq(edge, then)),
                    _ => Vec::new(),
                };
                out[to] = Some((number, facts));
            }
        }
    }
    out.into_iter().zip(edges).map(|(before, count)| before.filter(|_| count == 1)).collect()
}
