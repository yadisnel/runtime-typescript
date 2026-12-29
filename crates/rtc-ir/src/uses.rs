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
        match self {
            Op::Jump(edge)
            | Op::Begin { then: edge }
            | Op::Yield { then: edge, .. }
            | Op::Suspend { then: edge, .. } => {
                vec![edge]
            }
            Op::Branch { then, otherwise, .. } => vec![then, otherwise],
            Op::Switch { default, cases, .. } => [default].into_iter().chain(cases.iter().map(|(_, e)| e)).collect(),
            _ => Vec::new(),
        }
    }

    /// The values it reads, without the arguments of its edges.
    #[must_use]
    pub fn operands(&self) -> Vec<Value> {
        match self {
            Op::Int { args, .. }
            | Op::IntOrNull { args, .. }
            | Op::Binary { args, .. }
            | Op::Icmp { args, .. }
            | Op::Fcmp { args, .. } => args.to_vec(),
            Op::Unary { arg, .. } | Op::Convert { arg, .. } => vec![*arg],
            Op::Alloc { capacity: value, .. } | Op::MakeClosure { env: value, .. } | Op::Return(value) => {
                value.iter().copied().collect()
            }
            Op::StoreField { object, value, .. } | Op::BindClosure { closure: object, object: value } => {
                vec![*object, *value]
            }
            Op::LoadElem { array, index } | Op::LoadBytes { array, at: index, .. } => vec![*array, *index],
            Op::StoreElem { array, index, value, .. } | Op::StoreBytes { array, at: index, value, .. } => {
                vec![*array, *index, *value]
            }
            Op::ArrayPush { array, value, .. } => vec![*array, *value],
            Op::ArrayTruncate { array, length } => vec![*array, *length],
            Op::Call { args, .. } | Op::CallRuntime { args, .. } => args.clone(),
            Op::CallIndirect { closure: callee, args } | Op::CallVirtual { object: callee, args, .. } => {
                [*callee].into_iter().chain(args.iter().copied()).collect()
            }
            Op::PromiseResolve { promise: first, value: rest } | Op::Yield { value: first, tell: rest, .. } => {
                [*first].into_iter().chain(*rest).collect()
            }
            Op::PromiseReject { promise, error: other } | Op::PromiseWait { promise, state: other, .. } => {
                vec![*promise, *other]
            }
            Op::LoadField { object: value, .. }
            | Op::HasField { object: value, .. }
            | Op::StoreGlobal { value, .. }
            | Op::MakeUnion { value, .. }
            | Op::UnionPayload { value, .. }
            | Op::InstanceOf { value, .. }
            | Op::CheckedCast { value, .. }
            | Op::Branch { cond: value, .. }
            | Op::Switch { value, .. }
            | Op::Throw(value)
            | Op::PromiseOf { promise: value, .. }
            | Op::ArrayOf { object: value, .. }
            | Op::Suspend { promise: value, .. } => vec![*value],
            _ => Vec::new(),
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
        self.op.edges().into_iter().chain(&self.unwind).collect()
    }

    /// Every value it reads, the arguments of its edges included.
    #[must_use]
    pub fn uses(&self) -> Vec<Value> {
        let edges = self.all_edges();
        self.op.operands().into_iter().chain(edges.iter().flat_map(|e| e.args.iter().copied())).collect()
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
