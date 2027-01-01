//! What a function does that something reads: the rest goes.

use std::collections::BTreeMap;

use rtc_ir::inst::UnaryOp;
use rtc_ir::{Function, Inst, Module, Op, Type, Value};

use super::effects::{Effects, Scope, Written, makes_value};
use super::values::Values;

/// A place of a function: a block and a position in it.
pub(super) type Place = (usize, usize);

/// The fields that something reads of an object, a bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Fields(pub u64);

impl Fields {
    /// All of them: the object goes to code that is not known.
    pub const ALL: Self = Self(u64::MAX);

    fn one(field: u32) -> Self {
        // The last bit is that of no field, so that a mask with every other one is not that of an object that leaves.
        if field < u64::BITS - 1 { Self(1 << field) } else { Self::ALL }
    }

    fn holds(self, field: Option<u32>) -> bool {
        field.map_or(self.0 != 0, |field| self.0 & Self::one(field).0 != 0)
    }
}

/// The objects that a value may be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Origin {
    /// What makes them, in order: an allocation, or a call that gives one.
    sites: Vec<Value>,
    /// Whether it may be another one.
    is_open: bool,
}

impl Origin {
    fn join(&mut self, other: &Self) -> bool {
        let before = (self.sites.len(), self.is_open);
        for site in &other.sites {
            if let Err(at) = self.sites.binary_search(site) {
                self.sites.insert(at, *site);
            }
        }
        self.is_open |= other.is_open;
        before != (self.sites.len(), self.is_open)
    }
}

/// What the instructions of a function do.
enum Kind {
    /// It stays.
    Stays,
    /// It gives a value.
    Makes,
    /// It writes to these objects, to a field or to any, and may give a value.
    Writes(Vec<(Value, Option<u32>)>),
}

/// What stays of a function.
pub(super) struct Kept {
    /// Whether each instruction of each block stays.
    pub stays: Vec<Vec<bool>>,
    /// Whether something reads each value.
    pub live: Values<bool>,
    /// The fields that the function reads of what each call that stays gives; without those that it reads all of.
    pub asked: BTreeMap<Place, Fields>,
    /// How many calls, allocations and writes stay.
    pub size: usize,
}

struct Sweep<'f> {
    function: &'f Function,
    /// What the caller reads of the result.
    result: Fields,
    kinds: Vec<Vec<Kind>>,
    origins: Values<Origin>,
    /// The allocations: nothing else has their objects before the function gives them.
    made: Values<bool>,
    fields: Values<Fields>,
    live: Values<bool>,
    kept: Vec<Vec<bool>>,
    changed: bool,
}

/// What stays of `function`, of `module`, whose caller reads the fields `result` of what it gives.
pub(super) fn sweep(effects: &mut Effects<'_>, module: &Module, function: &Function, result: Fields) -> Kept {
    let scope = effects.scope(module, function, &[]);
    let kinds = function.blocks.iter().map(|block| {
        let of_inst = |inst: &Inst| kind(effects, &scope, inst);
        block.insts.iter().map(of_inst).collect()
    });
    let mut sweep = Sweep {
        function,
        result,
        kinds: kinds.collect(),
        origins: origins(function),
        made: Values::new(function),
        fields: Values::new(function),
        live: Values::new(function),
        kept: function.blocks.iter().map(|block| vec![false; block.insts.len()]).collect(),
        changed: true,
    };
    let allocations = insts(function).filter(|(_, inst)| matches!(inst.op, Op::Alloc { .. }));
    for made in allocations.filter_map(|(_, inst)| inst.result) {
        *sweep.made.of_mut(made) = true;
    }
    sweep.run();
    sweep.kept()
}

fn kind(effects: &mut Effects<'_>, scope: &Scope<'_>, inst: &Inst) -> Kind {
    match &inst.op {
        Op::StoreField { object, .. } if scope.may_refuse(*object) => Kind::Stays,
        Op::StoreField { object, field, .. } => Kind::Writes(vec![(*object, Some(*field))]),
        Op::Call { args, .. } | Op::CallRuntime { args, .. } => match effects.of_call(&inst.op, scope) {
            Some(written) => Kind::Writes(objects(&written, args)),
            None => Kind::Stays,
        },
        op if makes_value(op) => Kind::Makes,
        _ => Kind::Stays,
    }
}

fn objects(written: &Written, args: &[Value]) -> Vec<(Value, Option<u32>)> {
    written.iter().map(|param| (args[*param], None)).collect()
}

fn insts(function: &Function) -> impl Iterator<Item = (Place, &Inst)> {
    function
        .blocks
        .iter()
        .enumerate()
        .flat_map(|(block, data)| data.insts.iter().enumerate().map(move |(at, inst)| ((block, at), inst)))
}

/// The value that `op` gives in another way.
fn seen_again(op: &Op) -> Option<Value> {
    match op {
        Op::Convert { arg, .. } => Some(*arg),
        Op::MakeUnion { value, .. } | Op::UnionPayload { value, .. } | Op::CheckedCast { value, .. } => Some(*value),
        _ => None,
    }
}

/// The objects that each value of `function` may be.
fn origins(function: &Function) -> Values<Origin> {
    let open = Origin { is_open: true, ..Origin::default() };
    let mut out: Values<Origin> = Values::new(function);
    for param in &function.params {
        out.of_mut(param.value).is_open = true;
    }
    for (_, inst) in insts(function) {
        let Some(result) = inst.result else { continue };
        let of_result = match &inst.op {
            Op::Alloc { ty: Type::Struct(_), .. } | Op::Call { .. } => Origin { sites: vec![result], is_open: false },
            op if seen_again(op).is_some() => Origin::default(),
            _ => open.clone(),
        };
        *out.of_mut(result) = of_result;
    }
    // The first parameters of a block may be what the edge itself gives.
    let mut changed = true;
    while changed {
        changed = false;
        for (_, inst) in insts(function) {
            if let (Some(from), Some(result)) = (seen_again(&inst.op), inst.result) {
                changed |= flow(&mut out, from, result);
            }
            for edge in inst.all_edges() {
                let params = &function.blocks[edge.block.0 as usize].params;
                let filled = params.len() - edge.args.len();
                for param in &params[..filled] {
                    changed |= out.of_mut(param.value).join(&open);
                }
                for (param, arg) in params[filled..].iter().zip(&edge.args) {
                    changed |= flow(&mut out, *arg, param.value);
                }
            }
        }
    }
    out
}

fn flow(origins: &mut Values<Origin>, from: Value, to: Value) -> bool {
    origins.both(from, to).is_some_and(|(given, known)| known.join(given))
}

impl Sweep<'_> {
    fn run(&mut self) {
        while std::mem::take(&mut self.changed) {
            for block in (0..self.function.blocks.len()).rev() {
                for at in (0..self.function.blocks[block].insts.len()).rev() {
                    let inst = &self.function.blocks[block].insts[at];
                    if !self.kept[block][at] {
                        if !self.is_needed((block, at), inst) {
                            continue;
                        }
                        self.kept[block][at] = true;
                        self.changed = true;
                        self.read(inst);
                    }
                    self.read_edges(inst);
                }
            }
        }
    }

    fn is_needed(&self, (block, at): Place, inst: &Inst) -> bool {
        let is_read = || inst.result.is_some_and(|result| *self.live.of(result));
        match &self.kinds[block][at] {
            Kind::Stays => true,
            Kind::Makes => is_read(),
            Kind::Writes(objects) => {
                is_read() || objects.iter().any(|(object, field)| self.is_read_after(*object, *field))
            }
        }
    }

    /// Whether something may read what is written in `field` of `object`, or in any of them.
    fn is_read_after(&self, object: Value, field: Option<u32>) -> bool {
        let origin = self.origins.of(object);
        let of_site = |site: &Value| !self.made.of(*site) || self.fields.of(*site).holds(field);
        // Nothing is known of what no edge gives.
        origin.is_open || origin.sites.is_empty() || origin.sites.iter().any(of_site)
    }

    /// Notes what an instruction that stays reads.
    fn read(&mut self, inst: &Inst) {
        for value in inst.op.operands() {
            self.name(value);
        }
        match &inst.op {
            Op::LoadField { object, field } | Op::HasField { object, field } => {
                self.ask(*object, Fields::one(*field));
            }
            Op::StoreField { value, .. } => self.ask(*value, Fields::ALL),
            Op::Return(Some(value)) => self.ask(*value, self.result),
            Op::Convert { .. }
            | Op::MakeUnion { .. }
            | Op::UnionPayload { .. }
            | Op::CheckedCast { .. }
            | Op::InstanceOf { .. }
            | Op::ShapeIndex { .. }
            | Op::ArrayOf { .. }
            | Op::PromiseOf { .. }
            | Op::Icmp { .. }
            | Op::Unary { op: UnaryOp::UnionTag, .. } => {}
            op => {
                for value in op.operands() {
                    self.ask(value, Fields::ALL);
                }
            }
        }
    }

    /// Notes the arguments of the edges of `inst` for the parameters that something reads.
    fn read_edges(&mut self, inst: &Inst) {
        for edge in inst.all_edges() {
            let params = &self.function.blocks[edge.block.0 as usize].params;
            let given = params[params.len() - edge.args.len()..].iter().zip(&edge.args);
            for (_, arg) in given.filter(|(param, _)| *self.live.of(param.value)).collect::<Vec<_>>() {
                self.name(*arg);
            }
        }
    }

    fn name(&mut self, value: Value) {
        self.changed |= !std::mem::replace(self.live.of_mut(value), true);
    }

    /// Notes that something reads `fields` of `value`.
    fn ask(&mut self, value: Value, fields: Fields) {
        for site in &self.origins.of(value).sites {
            let known = self.fields.of_mut(*site);
            let all = Fields(known.0 | fields.0);
            self.changed |= all != *known;
            *known = all;
        }
    }

    fn kept(self) -> Kept {
        let (mut asked, mut size) = (BTreeMap::new(), 0);
        for (place, inst) in insts(self.function).filter(|((block, at), _)| self.kept[*block][*at]) {
            let is_call = matches!(inst.op, Op::Call { .. });
            if is_call || matches!(inst.op, Op::CallRuntime { .. } | Op::Alloc { .. } | Op::StoreField { .. }) {
                size += 1;
            }
            if let Some(result) = inst.result.filter(|_| is_call) {
                let fields = *self.fields.of(result);
                if fields != Fields::ALL {
                    asked.insert(place, fields);
                }
            }
        }
        Kept { stays: self.kept, live: self.live, asked, size }
    }
}
