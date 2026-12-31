//! What an instruction reads and where it goes: its operands, its edges and whether it can throw.

use crate::inst::{Edge, Inst, IntOp, Op, Overflow, Value};

impl Op {
    /// Whether it ends its block.
    #[must_use]
    pub fn is_terminator(&self) -> bool {
        matches!(
            self,
            Op::Jump(_)
                | Op::Branch { .. }
                | Op::Switch { .. }
                | Op::Return(_)
                | Op::Throw(_)
                | Op::Unreachable
                | Op::Begin { .. }
                | Op::Yield { .. }
                | Op::Suspend { .. }
        )
    }

    /// Whether it can throw; a call of a runtime function depends on the function
    /// ([`crate::Module::can_throw`]).
    #[must_use]
    pub fn may_throw(&self) -> bool {
        match self {
            Op::Int { op, overflow, .. } => {
                matches!(op, IntOp::Div | IntOp::Rem) || matches!(overflow, Overflow::Checked)
            }
            Op::Call { .. }
            | Op::CallIndirect { .. }
            | Op::CallVirtual { .. }
            | Op::CallRuntime { .. }
            | Op::CheckedCast { .. }
            | Op::Throw(_)
            | Op::PromiseWait { .. }
            // An array shown as one of a wider element has no room for every value of it, and a copy that the program
            // takes for the original is not written.
            | Op::StoreElem { .. }
            | Op::ArrayPush { .. }
            | Op::ArrayTruncate { .. }
            | Op::Suspend { .. } => true,
            _ => false,
        }
    }

    /// The edges it leaves by, without the unwind edge.
    #[must_use]
    pub fn edges(&self) -> Vec<&Edge> {
        let mut edges = Vec::new();
        self.each_edge(|edge| edges.push(edge));
        edges
    }

    /// Gives `take` each of [`Op::edges`].
    pub fn each_edge<'o>(&'o self, mut take: impl FnMut(&'o Edge)) {
        match self {
            Op::Jump(edge)
            | Op::Begin { then: edge }
            | Op::Yield { then: edge, .. }
            | Op::Suspend { then: edge, .. } => take(edge),
            Op::Branch { then, otherwise, .. } => {
                take(then);
                take(otherwise);
            }
            Op::Switch { default, cases, .. } => {
                take(default);
                for (_, edge) in cases {
                    take(edge);
                }
            }
            _ => {}
        }
    }

    /// The values it reads, without the arguments of its edges.
    #[must_use]
    pub fn operands(&self) -> Vec<Value> {
        let mut operands = Vec::new();
        self.each_operand(|value| operands.push(value));
        operands
    }

    /// Gives `take` each of [`Op::operands`].
    pub fn each_operand(&self, mut take: impl FnMut(Value)) {
        let mut all = |values: &[Value]| values.iter().copied().for_each(&mut take);
        match self {
            Op::Int { args, .. }
            | Op::IntOrNull { args, .. }
            | Op::Binary { args, .. }
            | Op::Icmp { args, .. }
            | Op::Fcmp { args, .. } => all(args),
            Op::Alloc { capacity: value, .. } | Op::MakeClosure { env: value, .. } | Op::Return(value) => {
                all(value.as_slice());
            }
            Op::StoreField { object: a, value: b, .. }
            | Op::BindClosure { closure: a, object: b }
            | Op::LoadElem { array: a, index: b }
            | Op::LoadBytes { array: a, at: b, .. }
            | Op::ArrayPush { array: a, value: b, .. }
            | Op::ArrayTruncate { array: a, length: b }
            | Op::PromiseReject { promise: a, error: b }
            | Op::PromiseWait { promise: a, state: b, .. } => all(&[*a, *b]),
            Op::StoreElem { array, index, value, .. } | Op::StoreBytes { array, at: index, value, .. } => {
                all(&[*array, *index, *value]);
            }
            Op::Call { args, .. } | Op::CallRuntime { args, .. } => all(args),
            Op::CallIndirect { closure: callee, args } | Op::CallVirtual { object: callee, args, .. } => {
                all(&[*callee]);
                all(args);
            }
            Op::PromiseResolve { promise: first, value: rest } | Op::Yield { value: first, tell: rest, .. } => {
                all(&[*first]);
                all(rest.as_slice());
            }
            Op::Unary { arg: value, .. }
            | Op::Convert { arg: value, .. }
            | Op::LoadField { object: value, .. }
            | Op::HasField { object: value, .. }
            | Op::StoreGlobal { value, .. }
            | Op::MakeUnion { value, .. }
            | Op::UnionPayload { value, .. }
            | Op::InstanceOf { value, .. }
            | Op::ShapeIndex { value, .. }
            | Op::CheckedCast { value, .. }
            | Op::Branch { cond: value, .. }
            | Op::Switch { value, .. }
            | Op::Throw(value)
            | Op::PromiseOf { promise: value, .. }
            | Op::ArrayOf { object: value, .. }
            | Op::Suspend { promise: value, .. } => all(&[*value]),
            _ => {}
        }
    }
}

impl Op {
    /// Replaces every value of [`Op::operands`] by what `map` gives for it.
    fn map_operands(&mut self, map: &impl Fn(Value) -> Value) {
        let each = |values: &mut [&mut Value]| values.iter_mut().for_each(|v| **v = map(**v));
        match self {
            Op::Int { args, .. }
            | Op::IntOrNull { args, .. }
            | Op::Binary { args, .. }
            | Op::Icmp { args, .. }
            | Op::Fcmp { args, .. } => each(&mut args.each_mut()),
            Op::Alloc { capacity: value, .. } | Op::MakeClosure { env: value, .. } | Op::Return(value) => {
                each(&mut value.iter_mut().collect::<Vec<_>>());
            }
            Op::StoreField { object: a, value: b, .. }
            | Op::BindClosure { closure: a, object: b }
            | Op::LoadElem { array: a, index: b }
            | Op::LoadBytes { array: a, at: b, .. }
            | Op::ArrayPush { array: a, value: b, .. }
            | Op::ArrayTruncate { array: a, length: b }
            | Op::PromiseReject { promise: a, error: b }
            | Op::PromiseWait { promise: a, state: b, .. } => each(&mut [a, b]),
            Op::StoreElem { array, index, value, .. } | Op::StoreBytes { array, at: index, value, .. } => {
                each(&mut [array, index, value]);
            }
            Op::Call { args, .. } | Op::CallRuntime { args, .. } => each(&mut args.iter_mut().collect::<Vec<_>>()),
            Op::CallIndirect { closure: callee, args } | Op::CallVirtual { object: callee, args, .. } => {
                each(&mut [callee]);
                each(&mut args.iter_mut().collect::<Vec<_>>());
            }
            Op::PromiseResolve { promise: first, value: rest } | Op::Yield { value: first, tell: rest, .. } => {
                each(&mut [first]);
                each(&mut rest.iter_mut().collect::<Vec<_>>());
            }
            Op::Unary { arg: value, .. }
            | Op::Convert { arg: value, .. }
            | Op::LoadField { object: value, .. }
            | Op::HasField { object: value, .. }
            | Op::StoreGlobal { value, .. }
            | Op::MakeUnion { value, .. }
            | Op::UnionPayload { value, .. }
            | Op::InstanceOf { value, .. }
            | Op::ShapeIndex { value, .. }
            | Op::CheckedCast { value, .. }
            | Op::Branch { cond: value, .. }
            | Op::Switch { value, .. }
            | Op::Throw(value)
            | Op::PromiseOf { promise: value, .. }
            | Op::ArrayOf { object: value, .. }
            | Op::Suspend { promise: value, .. } => each(&mut [value]),
            _ => {}
        }
    }
}

impl Inst {
    /// Every edge it leaves by, the unwind edge last.
    #[must_use]
    pub fn all_edges(&self) -> Vec<&Edge> {
        let mut edges = Vec::new();
        self.each_edge(|edge| edges.push(edge));
        edges
    }

    /// Gives `take` each of [`Inst::all_edges`].
    pub fn each_edge<'i>(&'i self, mut take: impl FnMut(&'i Edge)) {
        self.op.each_edge(&mut take);
        self.unwind.iter().for_each(take);
    }

    /// Every value it reads, the arguments of its edges included.
    #[must_use]
    pub fn uses(&self) -> Vec<Value> {
        let mut uses = Vec::new();
        self.each_use(|value| uses.push(value));
        uses
    }

    /// Gives `take` each of [`Inst::uses`].
    pub fn each_use(&self, mut take: impl FnMut(Value)) {
        self.op.each_operand(&mut take);
        self.each_edge(|edge| edge.args.iter().for_each(|value| take(*value)));
    }

    /// Replaces every value it reads, the arguments of its edges included, by what `map` gives for it.
    pub fn map_uses(&mut self, map: &impl Fn(Value) -> Value) {
        self.op.map_operands(map);
        for edge in self.all_edges_mut() {
            edge.args.iter_mut().for_each(|v| *v = map(*v));
        }
    }

    /// Every edge it leaves by, in the order of [`Inst::all_edges`].
    pub fn all_edges_mut(&mut self) -> Vec<&mut Edge> {
        let mut out: Vec<&mut Edge> = match &mut self.op {
            Op::Jump(edge)
            | Op::Begin { then: edge }
            | Op::Yield { then: edge, .. }
            | Op::Suspend { then: edge, .. } => {
                vec![edge]
            }
            Op::Branch { then, otherwise, .. } => vec![then, otherwise],
            Op::Switch { default, cases, .. } => {
                [default].into_iter().chain(cases.iter_mut().map(|(_, e)| e)).collect()
            }
            _ => Vec::new(),
        };
        out.extend(&mut self.unwind);
        out
    }
}
