//! What a function does with an object that it makes or gets: the values that name it, and whether something keeps it.

use std::collections::{BTreeMap, VecDeque};

use rtc_analysis::parallel::{Workers, in_parallel};
use rtc_ir::inst::UnaryOp;
use rtc_ir::{Function, Inst, Op, Program, Type, Value};
use rtc_types::fast_hash::{Map, Set};

/// A place of a function: a block and a position in it.
pub(super) type Place = (usize, usize);

/// What a function does with the object of a parameter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Use {
    /// It may be somewhere after the call: in another object, in a binding, or in code that is not known.
    kept: bool,
    /// It may be the result of the call.
    returned: bool,
}

/// The use of each parameter of the functions of a program. One that is not here keeps them all.
#[derive(Debug, Default)]
pub(super) struct Uses(Map<String, Vec<Use>>);

/// The places that read each value of a function.
#[derive(Debug)]
pub(super) struct Reads(Map<Value, Vec<Place>>);

/// An object in a function.
#[derive(Debug)]
pub(super) struct Object {
    /// The values that may point to it.
    pub names: Set<Value>,
    /// Whether something may have it after the function ends, its caller apart.
    pub kept: bool,
    /// Whether the function may return it.
    pub returned: bool,
}

impl Uses {
    /// The uses of the functions of `program`, from none to those that their code shows, until no one changes.
    pub fn new(program: &Program, workers: &dyn Workers) -> Self {
        let functions = program.modules.iter().flat_map(|module| &module.functions);
        // The state of a function that waits holds its parameters.
        let known: BTreeMap<&str, &Function> =
            functions.filter(|f| f.suspends.is_none()).map(|f| (&*f.name, f)).collect();
        let mut callers: Map<&str, Vec<&str>> = Map::default();
        for (name, function) in &known {
            for called in insts(function).filter_map(called) {
                callers.entry(called).or_default().push(name);
            }
        }
        // A function that gets no object does nothing with one, whatever the others do.
        let given = known.iter().filter(|(_, function)| function.params.iter().any(|param| may_be_object(&param.ty)));
        let given: Vec<(&str, &Function)> = given.map(|(name, function)| (*name, *function)).collect();
        let reads = in_parallel(workers, given.len(), |at| Reads::new(given[at].1));
        let reads: Map<&str, Reads> = given.iter().map(|(name, _)| *name).zip(reads).collect();
        let none = known.iter().map(|(name, f)| ((*name).to_owned(), vec![Use::default(); f.params.len()]));
        let mut out = Self(none.collect());
        let mut pending: VecDeque<&str> = given.iter().map(|(name, _)| *name).collect();
        let mut waiting: Set<&str> = pending.iter().copied().collect();
        while let Some(name) = pending.pop_front() {
            waiting.remove(name);
            let of_param = |param: &rtc_ir::Param| {
                if !may_be_object(&param.ty) {
                    return Use::default();
                }
                let object = reads[name].object(known[name], param.value, &out);
                Use { kept: object.kept, returned: object.returned }
            };
            let uses: Vec<Use> = known[name].params.iter().map(of_param).collect();
            if out.0[name] == uses {
                continue;
            }
            out.0.insert(name.to_owned(), uses);
            for caller in callers.get(name).into_iter().flatten() {
                if reads.contains_key(caller) && waiting.insert(caller) {
                    pending.push_back(caller);
                }
            }
        }
        out
    }

    fn of(&self, function: &str, param: usize) -> Use {
        let known = self.0.get(function).and_then(|uses| uses.get(param)).copied();
        known.unwrap_or(Use { kept: true, returned: true })
    }
}

impl Reads {
    pub fn new(function: &Function) -> Self {
        let mut reads: Map<Value, Vec<Place>> = Map::default();
        for (block, data) in function.blocks.iter().enumerate() {
            for (position, inst) in data.insts.iter().enumerate() {
                inst.each_use(|value| reads.entry(value).or_default().push((block, position)));
            }
        }
        Self(reads)
    }

    /// The object that `first` names in `function`.
    pub fn object(&self, function: &Function, first: Value, uses: &Uses) -> Object {
        let mut out = Object { names: std::iter::once(first).collect(), kept: false, returned: false };
        let mut pending = vec![first];
        while let Some(value) = pending.pop() {
            for (block, position) in self.0.get(&value).into_iter().flatten() {
                let inst = &function.blocks[*block].insts[*position];
                let mut named = out.read(inst, value, uses);
                for edge in inst.all_edges() {
                    // The parameters the edge itself fills come first.
                    let params = function.blocks[edge.block.0 as usize].params.iter().rev();
                    let given = params.zip(edge.args.iter().rev()).filter(|(_, arg)| **arg == value);
                    named.extend(given.map(|(param, _)| param.value));
                }
                pending.extend(named.into_iter().filter(|name| out.names.insert(*name)));
            }
        }
        out
    }
}

impl Object {
    /// Notes what `inst` does with the object, which `value` names. Gives the results that name it too.
    fn read(&mut self, inst: &Inst, value: Value, uses: &Uses) -> Vec<Value> {
        if !inst.op.operands().contains(&value) {
            return Vec::new();
        }
        match &inst.op {
            Op::LoadField { .. }
            | Op::HasField { .. }
            | Op::InstanceOf { .. }
            | Op::ShapeIndex { .. }
            | Op::Icmp { .. }
            | Op::ArrayOf { .. }
            | Op::PromiseOf { .. }
            | Op::Unary { op: UnaryOp::UnionTag, .. } => {}
            Op::StoreField { value: stored, .. } => self.kept |= *stored == value,
            Op::Convert { .. } | Op::MakeUnion { .. } | Op::UnionPayload { .. } | Op::CheckedCast { .. } => {
                return inst.result.into_iter().collect();
            }
            Op::Return(_) => self.returned = true,
            Op::Call { function, args } => {
                let given = args.iter().enumerate().filter(|(_, arg)| **arg == value);
                let given: Vec<Use> = given.map(|(param, _)| uses.of(function, param)).collect();
                self.kept |= given.iter().any(|one| one.kept);
                return inst.result.filter(|_| given.iter().any(|one| one.returned)).into_iter().collect();
            }
            _ => self.kept = true,
        }
        Vec::new()
    }
}

/// Whether a value of type `ty` may be an object with a shape.
pub(crate) fn may_be_object(ty: &Type) -> bool {
    matches!(ty, Type::Ptr | Type::Struct(_) | Type::Union(_))
}

/// The instructions of `function`.
pub(super) fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

/// The function that `inst` calls by its name.
pub(super) fn called(inst: &Inst) -> Option<&str> {
    if let Op::Call { function, .. } = &inst.op { Some(function) } else { None }
}
