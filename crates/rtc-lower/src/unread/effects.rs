//! The calls that only make values: they write to nothing that was there before, throw nothing and end. Running out of
//! memory or of stack does not count, nor does a text longer than the longest one, of 4 GiB.

use std::collections::{BTreeSet, HashMap};

use rtc_ir::inst::{ConvertOp, IntCond, Region, UnaryOp};
use rtc_ir::{Edge, Function, Inst, Module, Op, Program, Type, Value};

use super::values::Values;
use crate::async_sm::types_of;
use crate::shown::{Text, conversions};
use crate::tuple_reads::SHOWS;

/// The runtime functions that only make values or read them.
const PURE: [&str; 6] = [
    "rt_string_concat",
    "rt_string_length",
    "rt_string_char_code_at",
    "rt_integer_to_string",
    "rt_dynamic_find",
    "rt_dynamic_values",
];
/// The one that throws for a base that is not one from 2 to 36, its second argument.
const NUMBER: &str = "rt_number_to_string";
/// The one that writes to its argument and does no more.
const CAPTURE: &str = "rt_error_capture";

/// The member that each argument holds, when it is a union and the call says so.
pub(super) type Members = Vec<Option<u32>>;

/// The parameters that a call writes to.
pub(super) type Written = BTreeSet<usize>;

/// What the calls of a program do.
pub(super) struct Effects<'p> {
    program: &'p Program,
    /// The types of tuple that others are shown as. A write to one of them may throw, as `array_reads` makes it.
    shown: BTreeSet<Text>,
    places: HashMap<&'p str, (usize, usize)>,
    /// What each function writes to; none for one that does anything else, or that calls itself.
    known: HashMap<(String, Members), Option<Written>>,
}

/// Where the value that an instruction writes to comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Base {
    Param(usize),
    Made,
}

impl<'p> Effects<'p> {
    pub fn new(program: &'p Program) -> Self {
        let functions = program.modules.iter().enumerate().flat_map(|(module, data)| {
            data.functions.iter().enumerate().map(move |(at, function)| (&*function.name, (module, at)))
        });
        let shown = conversions(program, SHOWS).into_keys().collect();
        Self { program, shown, places: functions.collect(), known: HashMap::new() }
    }

    /// What is known of the values of `function`, of `module`, in a call whose arguments hold `members`.
    pub fn scope<'f>(&self, module: &'f Module, function: &'f Function, members: &'f [Option<u32>]) -> Scope<'f> {
        let mut scope = Scope::new(module, function, members);
        let is_shown = |ty: &Type| matches!(ty, Type::Struct(_)) && self.shown.contains(&module.identity(ty));
        let writes = |inst: &Inst| matches!(inst.op, Op::StoreField { .. });
        if !self.shown.is_empty() && function.blocks.iter().flat_map(|block| &block.insts).any(writes) {
            scope.shown = types_of(module, function).iter().map(is_shown).collect();
        }
        scope
    }

    /// The function `name` and its module.
    pub fn function(&self, name: &str) -> Option<(usize, &'p Function)> {
        let (module, at) = *self.places.get(name)?;
        Some((module, &self.program.modules[module].functions[at]))
    }

    /// The arguments that `op`, a call of `scope`, writes to; none when it does anything else.
    pub fn of_call(&mut self, op: &Op, scope: &Scope<'_>) -> Option<Written> {
        match op {
            Op::CallRuntime { function, .. } if PURE.contains(&&**function) => Some(Written::new()),
            Op::CallRuntime { function, args } if function == NUMBER => scope.is_base(args[1]).then(Written::new),
            Op::CallRuntime { function, .. } if function == CAPTURE => Some(Written::from([0])),
            Op::Call { function, args } => {
                self.of_function(function, args.iter().map(|arg| scope.member_of(*arg)).collect())
            }
            _ => None,
        }
    }

    fn of_function(&mut self, name: &str, members: Members) -> Option<Written> {
        let key = (name.to_owned(), members);
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        self.known.insert(key.clone(), None);
        let (module, function) = self.function(name)?;
        let scope = self.scope(&self.program.modules[module], function, &key.1);
        let written = self.of_body(function, &scope);
        self.known.insert(key, written.clone());
        written
    }

    /// What the code of `function` that a call may reach writes to; none when it does anything else or may go on for ever.
    fn of_body(&mut self, function: &Function, scope: &Scope<'_>) -> Option<Written> {
        if function.suspends.is_some() {
            return None;
        }
        let mut written = Written::new();
        for block in reached(function, scope)? {
            for inst in &function.blocks[block].insts {
                match &inst.op {
                    Op::StoreField { object, .. } if scope.may_refuse(*object) => return None,
                    Op::StoreField { object, .. } => written.extend(scope.written(*object)?),
                    Op::Call { args, .. } | Op::CallRuntime { args, .. } => {
                        for param in self.of_call(&inst.op, scope)? {
                            written.extend(scope.written(args[param])?);
                        }
                    }
                    op if makes_value(op) || matches!(op, Op::Jump(_) | Op::Branch { .. } | Op::Switch { .. }) => {}
                    Op::Return(_) => {}
                    _ => return None,
                }
            }
        }
        Some(written)
    }
}

/// Whether `op` only gives a value. What it gives goes when nothing reads it.
pub(super) fn makes_value(op: &Op) -> bool {
    match op {
        Op::Iconst { .. }
        | Op::Fconst { .. }
        | Op::Strconst(_)
        | Op::Bigconst(_)
        | Op::Bytesconst(_)
        | Op::LoadConstant(_)
        | Op::Null
        | Op::Undefined
        | Op::Int { .. }
        | Op::IntOrNull { .. }
        | Op::Binary { .. }
        | Op::Unary { .. }
        | Op::Convert { .. }
        | Op::Icmp { .. }
        | Op::Fcmp { .. }
        | Op::LoadField { .. }
        | Op::HasField { .. }
        | Op::LoadElem { .. }
        | Op::LoadGlobal(_)
        | Op::MakeUnion { .. }
        | Op::UnionPayload { .. }
        | Op::InstanceOf { .. }
        | Op::ShapeIndex { .. }
        | Op::ArrayOf { .. }
        | Op::PromiseOf { .. }
        | Op::MakeClosure { .. }
        | Op::BindClosure { .. } => !op.may_throw(),
        Op::Alloc { region, .. } => *region != Region::Place,
        _ => false,
    }
}

/// The blocks that a call of `function` may reach; none when it may come back to one.
fn reached(function: &Function, scope: &Scope<'_>) -> Option<Vec<usize>> {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        Never,
        Open,
        Closed,
    }
    let mut seen = vec![Seen::Never; function.blocks.len()];
    let mut out = Vec::new();
    let mut pending = vec![(0, false)];
    while let Some((block, is_left)) = pending.pop() {
        if is_left {
            seen[block] = Seen::Closed;
            continue;
        }
        match seen[block] {
            Seen::Closed => continue,
            Seen::Open => return None,
            Seen::Never => {}
        }
        seen[block] = Seen::Open;
        out.push(block);
        pending.push((block, true));
        let last = function.blocks[block].insts.last();
        for next in last.into_iter().flat_map(|inst| scope.taken(&inst.op)).map(|edge| edge.block.0 as usize) {
            match seen[next] {
                Seen::Open => return None,
                Seen::Closed => {}
                Seen::Never => pending.push((next, false)),
            }
        }
    }
    Some(out)
}

/// Where a value comes from.
#[derive(Clone, Copy, Default)]
enum Source<'f> {
    /// The parameter at this position.
    Param(usize),
    Made(&'f Op),
    /// A parameter of a block.
    #[default]
    Edge,
}

/// What is known of the values of a function in one of its calls.
pub(super) struct Scope<'f> {
    module: &'f Module,
    members: &'f [Option<u32>],
    values: Values<Source<'f>>,
    /// Whether each value is a tuple of a type that others are shown as; empty when the program has none.
    shown: Vec<bool>,
}

impl<'f> Scope<'f> {
    /// The values of `function`, of `module`, in a call whose arguments hold `members`.
    fn new(module: &'f Module, function: &'f Function, members: &'f [Option<u32>]) -> Self {
        let mut values = Values::new(function);
        for (at, param) in function.params.iter().enumerate() {
            *values.of_mut(param.value) = Source::Param(at);
        }
        for inst in function.blocks.iter().flat_map(|block| &block.insts) {
            if let Some(result) = inst.result {
                *values.of_mut(result) = Source::Made(&inst.op);
            }
        }
        Self { module, members, values, shown: Vec::new() }
    }

    /// Whether a write to `object` may throw: it is shown as a tuple of another type, and may have no room for the value.
    pub fn may_refuse(&self, object: Value) -> bool {
        self.shown.get(object.0 as usize).is_some_and(|is_shown| *is_shown)
            && !matches!(self.made(object), Some(Op::Alloc { .. }))
    }

    /// The instruction that gives `value`.
    fn made(&self, value: Value) -> Option<&'f Op> {
        match self.values.of(value) {
            Source::Made(op) => Some(op),
            Source::Param(_) | Source::Edge => None,
        }
    }

    /// Whether `value` is a constant that is the base of a number in a text.
    fn is_base(&self, value: Value) -> bool {
        matches!(self.made(value), Some(Op::Iconst { value: 2..=36, .. }))
    }

    /// The member that `value` holds, when its code says it and its value cannot say another: a list says in its header
    /// what it is.
    fn member_of(&self, value: Value) -> Option<u32> {
        if let Source::Param(param) = self.values.of(value) {
            return self.members.get(*param).copied().flatten();
        }
        let Op::MakeUnion { union, member, .. } = self.made(value)? else { return None };
        let ty = self.module.unions.get(*union as usize)?.get(*member as usize)?;
        let is_told = matches!(
            ty,
            Type::Undefined | Type::Null | Type::Str | Type::F64 | Type::F32 | Type::I1 | Type::I32 | Type::I64
        );
        is_told.then_some(*member)
    }

    /// The answer of the condition `value`, when the members that are known give it.
    fn answer(&self, value: Value) -> Option<bool> {
        match self.made(value)? {
            Op::Iconst { value, .. } => Some(*value != 0),
            Op::Unary { op: UnaryOp::Bnot, arg } => self.answer(*arg).map(|answer| !answer),
            Op::Icmp { cond, args: [tag, member] } => {
                let is_same = self.tag(*tag)? == self.tag(*member)?;
                match cond {
                    IntCond::Eq => Some(is_same),
                    IntCond::Ne => Some(!is_same),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The tag of a union that is known, or a constant.
    fn tag(&self, value: Value) -> Option<i64> {
        match self.made(value)? {
            Op::Unary { op: UnaryOp::UnionTag, arg } => self.member_of(*arg).map(i64::from),
            Op::Iconst { ty: Type::I32, value } => Some(*value),
            _ => None,
        }
    }

    /// The edges that the code may leave a block by, which ends in `op`.
    fn taken<'o>(&self, op: &'o Op) -> Vec<&'o Edge> {
        match op {
            Op::Branch { cond, then, otherwise } => match self.answer(*cond) {
                Some(true) => vec![then],
                Some(false) => vec![otherwise],
                None => vec![then, otherwise],
            },
            Op::Switch { value, default, cases } => match self.tag(*value) {
                Some(tag) => vec![cases.iter().find(|(case, _)| *case == tag).map_or(default, |(_, edge)| edge)],
                None => op.edges(),
            },
            _ => op.edges(),
        }
    }

    /// The parameter that a write to `object` changes, if it changes one; `None` when the object is not known.
    fn written(&self, object: Value) -> Option<Written> {
        self.base(object).map(|base| match base {
            Base::Param(at) => Written::from([at]),
            Base::Made => Written::new(),
        })
    }

    fn base(&self, value: Value) -> Option<Base> {
        if let Source::Param(param) = self.values.of(value) {
            return Some(Base::Param(*param));
        }
        match self.made(value)? {
            Op::Alloc { .. } => Some(Base::Made),
            Op::Convert { op: ConvertOp::Cast, arg, .. }
            | Op::MakeUnion { value: arg, .. }
            | Op::UnionPayload { value: arg, .. } => self.base(*arg),
            _ => None,
        }
    }
}
