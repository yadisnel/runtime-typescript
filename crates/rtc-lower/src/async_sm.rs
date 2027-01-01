//! The state machines of the `async` functions and of the generators. It runs after every other
//! lowering and sees plain control flow: a function with `suspend` points becomes one that allocates its state and starts
//! it, and another that goes on from the point the state says. The state holds the promise and the values that are live
//! across a suspension. The body of a generator becomes one that runs up to its `begin` and gives a function with the
//! state, which goes on from there each time it is called.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use rtc_analysis::parallel::{Here, Workers, largest_first};
use rtc_ir::cfg;
use rtc_ir::inst::{ConvertOp, IntCond, Region, UnaryOp};
use rtc_ir::regions::Regions;
use rtc_ir::typing::Typing;
use rtc_ir::{BlockId, Edge, Field, Function, Inst, Module, Op, Program, Shape, Signature, Suspends, Type, Value};

use crate::body::{Body, Var};
use crate::locals::{Named, Origin};
use crate::ssa::index;

/// The first field of every state: the number of the point to go on from, 0 at the start.
const STATE: u32 = 0;
/// The promise of an `async` function. It is null in a generator that waits: the stacks of errors look for who waits for the
/// state of any function that does (`Waiting` of `rt-abi`).
const PROMISE: u32 = 1;
/// The first argument of the last call that goes on with a generator that waits.
const FIRST_ARGUMENT: u32 = 2;
/// The state of a promise that was rejected.
const REJECTED: i64 = 2;

/// Replaces every `async` function of `program`, and the reads of arrays and of promises shown as others.
///
/// # Panics
///
/// When a function reads a value that a path to it does not define: the verifier refuses it.
pub fn split(program: &mut Program) {
    split_with(program, &Here);
}

/// The same with `workers`: the functions of a module need nothing of the other ones.
///
/// # Panics
///
/// As [`split`].
pub fn split_with(program: &mut Program, workers: &dyn Workers) {
    crate::array_reads::change(program, workers);
    each_module(program, workers, |module| {
        let mut position = 0;
        while position < module.functions.len() {
            let Some(region) = module.functions[position].suspends else {
                position += 1;
                continue;
            };
            let parts = Source::new(module, &module.functions[position], region).split();
            let count = parts.functions.len();
            module.functions.splice(position..=position, parts.functions);
            module.shapes.extend(parts.shape);
            (position..position + count).for_each(|index| add_barriers(module, index));
            position += count;
        }
    });
    crate::promise_reads::change(program, workers);
}

/// Does `change` to each module of `program`, which sees nothing of the other ones.
pub(crate) fn each_module(program: &mut Program, workers: &dyn Workers, change: impl Fn(&mut Module) + Sync) {
    let order = largest_first(&program.modules.iter().map(Module::size).collect::<Vec<_>>());
    let modules: Vec<Mutex<Module>> = std::mem::take(&mut program.modules).into_iter().map(Mutex::new).collect();
    workers.each(modules.len(), &|at| change(&mut modules[order[at]].lock().expect("no thread stopped with a module")));
    let done = modules.into_iter().map(|module| module.into_inner().expect("no thread stopped with a module"));
    program.modules = done.collect();
}

/// What an `async` function or a generator becomes.
struct Parts {
    functions: Vec<Function>,
    /// The shape of the state; none for a function that never waits.
    shape: Option<Shape>,
}

/// Why the function stops at a point.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// It waits for a promise.
    Wait(Value),
    /// The generator begins when it is asked for its first value.
    Begin,
    /// The generator gave a value.
    Yield,
}

/// A point where the function stops.
struct Point<'m> {
    stop: Stop,
    then: &'m Edge,
    unwind: Option<&'m Edge>,
    /// The values it goes on with, the promise it waits for among them.
    live: BTreeSet<Value>,
}

/// The function, with what the pass knows of it.
struct Source<'m> {
    module: &'m Module,
    function: &'m Function,
    regions: Suspends,
    types: Vec<Type>,
    /// The type of the value of the promise.
    result: Type,
    /// The signature of the function that goes on with a generator.
    turns: Option<Signature>,
    /// The values each block reads, or lets a later one read, that it does not define.
    live: Vec<BTreeSet<Value>>,
}

impl<'m> Source<'m> {
    fn new(module: &'m Module, function: &'m Function, regions: Suspends) -> Self {
        let result = if let Type::Promise(value) = &function.ret { (**value).clone() } else { Type::Void };
        let turns = match &function.ret {
            Type::Closure(signature) if regions.promise.is_none() => Some((**signature).clone()),
            _ => None,
        };
        Self {
            module,
            function,
            regions,
            types: types_of(module, function),
            result,
            turns,
            live: live_values(function),
        }
    }

    fn ty(&self, value: Value) -> Type {
        self.types[value.0 as usize].clone()
    }

    fn insts(&self) -> impl Iterator<Item = &'m Inst> {
        self.function.blocks.iter().flat_map(|block| &block.insts)
    }

    /// The points where it stops, in the order of its text.
    fn points(&self) -> Vec<Point<'m>> {
        let stops = self.insts().filter_map(|inst| match &inst.op {
            Op::Suspend { promise, then } => Some((Stop::Wait(*promise), then, inst.unwind.as_ref())),
            Op::Begin { then } => Some((Stop::Begin, then, None)),
            Op::Yield { then, .. } => Some((Stop::Yield, then, None)),
            _ => None,
        });
        let point = |(stop, then, unwind): (Stop, &'m Edge, Option<&'m Edge>)| {
            let mut live = BTreeSet::new();
            live.extend(if let Stop::Wait(promise) = stop { Some(promise) } else { None });
            live.extend([Some(then), unwind].into_iter().flatten().flat_map(|e| entering(&self.live, e)));
            Point { stop, then, unwind, live }
        };
        stops.map(point).collect()
    }

    /// The types of the arguments that the state of a generator with these `points` keeps while its code runs: those of a
    /// call, when what goes on with it may also be the end of a wait.
    fn kept_arguments(&self, points: &[Point<'_>]) -> &[Type] {
        let waits = points.iter().any(|point| matches!(point.stop, Stop::Wait(_)));
        self.turns.as_ref().filter(|_| waits).map_or(&[], |turns| &turns.params)
    }

    /// The constants, which the code makes again instead of keeping them.
    fn constants(&self) -> BTreeMap<Value, &'m Op> {
        let constant = |inst: &'m Inst| match &inst.op {
            op @ (Op::Iconst { .. } | Op::Fconst { .. } | Op::Strconst(_) | Op::Null | Op::Undefined) => {
                Some((inst.result?, op))
            }
            _ => None,
        };
        self.insts().filter_map(constant).collect()
    }

    fn split(&self) -> Parts {
        let points = self.points();
        if points.is_empty() {
            return Parts { functions: vec![self.straight()], shape: None };
        }
        let state = Type::Struct(index(self.module.shapes.len()));
        let slots = Slots::new(self, &points);
        let resume = format!("{}.@resume", self.function.name);
        let resumed = self.resumed(&state, &slots, &points, &resume);
        let functions = match &self.turns {
            None => vec![self.start(&state, &slots, &resume), resumed],
            Some(_) if slots.arguments.is_empty() => vec![self.begun(&state, &slots, &points, &resume), resumed],
            Some(_) => {
                let next = format!("{}.@next", self.function.name);
                vec![self.begun(&state, &slots, &points, &next), self.next(&state, &slots, (&next, &resume)), resumed]
            }
        };
        Parts { functions, shape: Some(slots.shape(self)) }
    }

    /// The function the program calls for a generator: it runs the code up to its `begin`, and gives `next` with the state.
    fn begun(&self, state: &Type, slots: &Slots, points: &[Point<'m>], next: &str) -> Function {
        let mut body = Body::new(self.function.span);
        let params: Vec<Value> = self.function.params.iter().map(|p| body.param(p.ty.clone())).collect();
        let mut copy = Copy::new(self, body, None, &[]);
        for (param, value) in self.function.params.iter().zip(params) {
            copy.values[param.value.0 as usize] = value;
        }
        copy.starts = points.iter().find(|point| point.stop == Stop::Begin).map(|point| (point, slots, state, next));
        copy.blocks();
        self.finished(copy, self.function.name.clone(), self.function.ret.clone())
    }

    /// The function that keeps the arguments of a call in the state and goes on with a generator that waits.
    fn next(&self, state: &Type, slots: &Slots, (name, resume): (&str, &str)) -> Function {
        let mut body = Body::new(self.function.span);
        let object = body.param(state.clone());
        for (field, ty) in (FIRST_ARGUMENT..).zip(&slots.arguments) {
            let value = body.param(ty.clone());
            body.effect(Op::StoreField { object, field, value, barrier: self.module.is_collected(ty) });
        }
        body.effect(Op::Call { function: resume.to_owned(), args: vec![object] });
        body.end(Op::Return(None));
        self.finished(Copy::new(self, body, None, &[]), name.to_owned(), Type::Void)
    }

    /// The promise of an `async` function, pending.
    fn promise(&self, body: &mut Body) -> Value {
        let region = self.regions.promise.unwrap_or(Region::Heap);
        body.emit(Op::PromiseNew { region, ty: self.result.clone() }, self.function.ret.clone())
    }

    /// A function that never stops: its promise is settled when it returns.
    fn straight(&self) -> Function {
        let mut body = Body::new(self.function.span);
        let params: Vec<Value> = self.function.params.iter().map(|p| body.param(p.ty.clone())).collect();
        let promise = self.regions.promise.map(|_| Promise::Value(self.promise(&mut body)));
        let mut copy = Copy::new(self, body, promise, &[]);
        for (param, value) in self.function.params.iter().zip(params) {
            copy.values[param.value.0 as usize] = value;
        }
        copy.blocks();
        self.finished(copy, self.function.name.clone(), self.function.ret.clone())
    }

    /// The function the program calls: it makes the state and runs the code up to the first wait.
    fn start(&self, state: &Type, slots: &Slots, resume: &str) -> Function {
        let mut body = Body::new(self.function.span);
        let params: Vec<Value> = self.function.params.iter().map(|p| body.param(p.ty.clone())).collect();
        let alloc = Op::Alloc { region: self.regions.state, ty: state.clone(), capacity: None };
        let object = body.emit(alloc, state.clone());
        let promise = self.promise(&mut body);
        body.effect(Op::StoreField { object, field: PROMISE, value: promise, barrier: true });
        for (param, value) in self.function.params.iter().zip(params) {
            if let Some(field) = slots.fields.get(&param.value) {
                let barrier = self.module.is_collected(&param.ty);
                body.effect(Op::StoreField { object, field: *field, value, barrier });
            }
        }
        body.effect(Op::Call { function: resume.to_owned(), args: vec![object] });
        body.end(Op::Return(Some(promise)));
        let copy = Copy::new(self, body, Some(Promise::Value(promise)), &[]);
        self.finished(copy, self.function.name.clone(), self.function.ret.clone())
    }

    /// The function that goes on from the point of the state.
    fn resumed(&self, state: &Type, slots: &Slots, points: &[Point<'m>], name: &str) -> Function {
        let mut body = Body::new(self.function.span);
        let object = body.param(state.clone());
        let is_called = slots.arguments.is_empty();
        let turns = self.turns.as_ref().filter(|_| is_called);
        let given = turns.map(|turns| turns.params.iter().map(|ty| body.param(ty.clone())).collect());
        let promise = self.regions.promise.map(|_| Promise::Field(object));
        let mut copy = Copy::new(self, body, promise, points);
        let resumes: Vec<BlockId> = points.iter().map(|_| copy.body.block()).collect();
        let first = points.iter().position(|point| point.stop == Stop::Begin).map(|at| resumes[at]);
        let begin = first.unwrap_or_else(|| copy.body.block());
        let at = copy.body.emit(Op::LoadField { object, field: STATE }, Type::I32);
        let cases = (1..).zip(&resumes).filter(|(_, block)| **block != begin);
        let cases = cases.map(|(number, block)| (number, crate::body::to(*block))).collect();
        copy.body.end(Op::Switch { value: at, default: crate::body::to(begin), cases });
        if first.is_none() {
            copy.body.go_to(begin);
            copy.take_params(slots, object);
        }
        let waits = Waits { object, slots, points, name, given, next: 0 };
        for (point, block) in points.iter().zip(resumes) {
            copy.body.go_to(block);
            match point.stop {
                Stop::Wait(promise) => copy.resume(point, promise, &waits),
                Stop::Begin | Stop::Yield => copy.turn(point, &waits),
            }
        }
        copy.waits = Some(waits);
        copy.blocks();
        let ret = turns.map_or(Type::Void, |turns| turns.ret.clone());
        self.finished(copy, name.to_owned(), ret)
    }

    fn finished(&self, copy: Copy<'_, 'm>, name: String, ret: Type) -> Function {
        let origin = |value: Value| match copy.vars.get(&value) {
            Some(var) => Origin::Var(*var),
            None => Origin::Value(copy.values[value.0 as usize]),
        };
        let named = self.function.locals.iter().map(|local| Named {
            name: local.name.clone(),
            origin: origin(local.value),
            path: local.path.clone(),
            call: local.call,
        });
        let named: Vec<Named> = named.collect();
        // Every value the code reads is defined on each path to it: the function was in SSA form, and a wait keeps
        // what is live after it.
        let (params, locals, blocks) = copy.body.finish(&named).expect("a value that every path to its use defines");
        let (span, inlined) = (self.function.span, self.function.inlined.clone());
        Function { name, params, ret, suspends: None, span, inlined, locals, blocks }
    }
}

/// The field of the state that holds each value; two values that no wait keeps at once can share one.
struct Slots {
    fields: BTreeMap<Value, u32>,
    /// The types of the fields for the arguments of a call that goes on with a generator.
    arguments: Vec<Type>,
    types: Vec<Type>,
}

impl Slots {
    fn new(source: &Source<'_>, points: &[Point<'_>]) -> Self {
        let constants = source.constants();
        let mut together: Vec<BTreeSet<Value>> = points.iter().map(|point| point.live.clone()).collect();
        if source.turns.is_none() {
            together.push(source.live[0].clone());
        }
        // The number of the point, the promise and the arguments come first. A generator that never waits has the number.
        let arguments = source.kept_arguments(points).to_vec();
        let has_promise = source.turns.is_none() || !arguments.is_empty();
        let first = 1 + arguments.len() + usize::from(has_promise);
        for set in &mut together {
            set.retain(|value| !constants.contains_key(value));
        }
        let all: BTreeSet<Value> = together.iter().flatten().copied().collect();
        let mut out = Self { fields: BTreeMap::new(), arguments, types: Vec::new() };
        for value in all {
            let ty = source.ty(value);
            let sets = together.iter().filter(|set| set.contains(&value));
            let taken: BTreeSet<u32> = sets.flatten().filter_map(|other| out.fields.get(other)).copied().collect();
            let slot = |slot: &usize| index(slot + first);
            let free = (0..out.types.len()).find(|i| out.types[*i] == ty && !taken.contains(&slot(i)));
            let found = free.unwrap_or_else(|| {
                out.types.push(ty);
                out.types.len() - 1
            });
            out.fields.insert(value, slot(&found));
        }
        out
    }

    fn shape(&self, source: &Source<'_>) -> Shape {
        let field = |name: String, ty: Type| Field { name, ty, optional: false };
        let promise = match (&source.turns, self.arguments.is_empty()) {
            (None, _) => Some(source.function.ret.clone()),
            (Some(_), false) => Some(Type::Promise(Box::new(Type::Void))),
            (Some(_), true) => None,
        };
        let promise = promise.map(|ty| field("promise".to_owned(), ty));
        let arguments = self.arguments.iter().enumerate().map(|(at, ty)| field(format!("argument{at}"), ty.clone()));
        let first = [field("state".to_owned(), Type::I32)].into_iter().chain(promise).chain(arguments);
        let rest = self.types.iter().enumerate().map(|(slot, ty)| field(format!("value{slot}"), ty.clone()));
        Shape {
            name: format!("{}.@state", source.function.name),
            extends: None,
            vtable: None,
            fields: first.chain(rest).collect(),
        }
    }
}

/// Where the code finds the promise of the function.
#[derive(Clone, Copy)]
enum Promise {
    Value(Value),
    /// In the state.
    Field(Value),
}

/// What the copy needs to stop at each point.
struct Waits<'c, 'm> {
    object: Value,
    slots: &'c Slots,
    points: &'c [Point<'m>],
    /// The function to go on with.
    name: &'c str,
    /// The arguments of the call that goes on with a generator; none when they are in the state.
    given: Option<Vec<Value>>,
    /// The number of the next point.
    next: usize,
}

/// The code of the function copied into another one.
struct Copy<'c, 'm> {
    source: &'c Source<'m>,
    body: Body,
    /// None in a generator.
    promise: Option<Promise>,
    /// The value that stands for each one.
    values: Vec<Value>,
    /// The variables of the values that a wait gives again.
    vars: BTreeMap<Value, Var>,
    /// The number of each block.
    numbers: Vec<BlockId>,
    /// The block that rejects the promise with the error it gets.
    failed: BlockId,
    waits: Option<Waits<'c, 'm>>,
    /// In the code before the `begin` of a generator: that point, the type of the state, and the function to give.
    starts: Option<(&'c Point<'m>, &'c Slots, &'c Type, &'c str)>,
}

/// The stores of `function` that lack a barrier, by the position of their block and their own. Their object was made in
/// the arena before a wait, and what gives it back does not say so.
fn without_barrier(module: &Module, function: &Function) -> Vec<(usize, usize)> {
    let regions = Regions::new(function);
    let types = types_of(module, function);
    let insts = function
        .blocks
        .iter()
        .enumerate()
        .flat_map(|(at, block)| (0..).zip(&block.insts).map(move |(i, inst)| ((at, i), inst)));
    let lacks = |inst: &Inst| match &inst.op {
        Op::StoreField { object: target, value, barrier: false, .. }
        | Op::StoreElem { array: target, value, barrier: false, .. }
        | Op::ArrayPush { array: target, value, barrier: false } => {
            regions.may_be_in_heap(*target) && module.is_collected(&types[value.0 as usize])
        }
        _ => false,
    };
    insts.filter(|(_, inst)| lacks(inst)).map(|(place, _)| place).collect()
}

/// Gives a barrier to the stores of the function `index` of `module` that lack it.
fn add_barriers(module: &mut Module, index: usize) {
    for (block, inst) in without_barrier(module, &module.functions[index]) {
        if let Op::StoreField { barrier, .. } | Op::StoreElem { barrier, .. } | Op::ArrayPush { barrier, .. } =
            &mut module.functions[index].blocks[block].insts[inst].op
        {
            *barrier = true;
        }
    }
}

impl<'c, 'm> Copy<'c, 'm> {
    fn new(source: &'c Source<'m>, mut body: Body, promise: Option<Promise>, points: &[Point<'m>]) -> Self {
        let values = source.types.iter().map(|ty| body.new_value(ty.clone())).collect();
        let kept: BTreeSet<Value> = points.iter().flat_map(|point| &point.live).copied().collect();
        let vars = kept.into_iter().map(|value| (value, body.var(source.ty(value)))).collect();
        let numbers = source.function.blocks.iter().map(|_| body.block()).collect();
        let failed = body.block();
        Self { source, body, promise, values, vars, numbers, failed, waits: None, starts: None }
    }

    /// The value that stands for `value` here.
    fn get(&mut self, value: Value) -> Value {
        match self.vars.get(&value) {
            Some(var) => self.body.get(*var),
            None => self.values[value.0 as usize],
        }
    }

    /// Gives the variable of `value`, if it has one, the value just defined.
    fn keep(&mut self, value: Value) {
        if let Some(var) = self.vars.get(&value) {
            self.body.set(*var, self.values[value.0 as usize]);
        }
    }

    fn edge(&mut self, edge: &Edge, first: Vec<Value>) -> Edge {
        let rest: Vec<Value> = edge.args.iter().map(|arg| self.get(*arg)).collect();
        Edge { block: self.numbers[edge.block.0 as usize], args: first.into_iter().chain(rest).collect() }
    }

    /// Where an error that nothing catches goes: the promise gets it, and that of a generator leaves the function.
    fn uncaught(&self) -> Option<Edge> {
        self.promise.map(|_| crate::body::to(self.failed))
    }

    /// Takes the parameters of the function from the state, and goes on with its code.
    fn take_params(&mut self, slots: &Slots, object: Value) {
        for param in &self.source.function.params {
            if let Some(field) = slots.fields.get(&param.value) {
                let value = self.values[param.value.0 as usize];
                self.body.define(value, Op::LoadField { object, field: *field });
                self.keep(param.value);
            }
        }
        self.body.jump(self.numbers[0]);
    }

    /// Copies every block, and adds the one that rejects.
    fn blocks(&mut self) {
        let function = self.source.function;
        self.body.jump(self.numbers[0]);
        for (block, number) in function.blocks.iter().zip(self.numbers.clone()) {
            self.body.go_to(number);
            for param in &block.params {
                self.body.take_param(number, self.values[param.value.0 as usize]);
                self.keep(param.value);
            }
            for inst in &block.insts {
                self.body.span = inst.span;
                self.inst(inst);
            }
        }
        self.body.span = function.span;
        self.body.go_to(self.failed);
        let error = self.body.block_param(self.failed, Type::Ptr);
        if let Some(promise) = self.own_promise() {
            self.body.effect(Op::PromiseReject { promise, error });
        }
        self.leave();
    }

    fn own_promise(&mut self) -> Option<Value> {
        Some(match self.promise? {
            Promise::Value(value) => value,
            Promise::Field(object) => {
                self.body.emit(Op::LoadField { object, field: PROMISE }, self.source.function.ret.clone())
            }
        })
    }

    /// Returns, its promise settled or waiting.
    fn leave(&mut self) {
        let value = if let Some(Promise::Value(value)) = self.promise { Some(value) } else { None };
        self.body.end(Op::Return(value));
    }

    fn inst(&mut self, inst: &'m Inst) {
        match (&inst.op, &inst.unwind) {
            (Op::Suspend { .. } | Op::Begin { .. } | Op::Yield { .. }, _) => self.stop(&inst.op),
            (Op::Return(value), _) => {
                let value = value.map(|value| self.get(value));
                let Some(promise) = self.own_promise() else { return self.body.end(Op::Return(value)) };
                self.body.effect(Op::PromiseResolve { promise, value });
                self.leave();
            }
            (Op::PromiseOwn, _) => {
                let ty = self.source.function.ret.clone();
                let op = match self.promise {
                    Some(Promise::Value(promise)) => Op::Convert { op: ConvertOp::Cast, ty, arg: promise },
                    Some(Promise::Field(object)) => Op::LoadField { object, field: PROMISE },
                    // The verifier refuses it in a generator.
                    None => Op::Undefined,
                };
                let result = inst.result.map(|value| self.values[value.0 as usize]);
                self.body.push_inst(Inst { op, result, ..inst.clone() });
                if let Some(value) = inst.result {
                    self.keep(value);
                }
            }
            (Op::Throw(error), None) if self.promise.is_some() => {
                let error = self.get(*error);
                self.body.jump_with(self.failed, error);
            }
            _ => self.copied(inst),
        }
    }

    /// Any other instruction: an error it throws that nothing catches rejects the promise.
    fn copied(&mut self, inst: &'m Inst) {
        let reads: BTreeMap<Value, Value> = inst.uses().into_iter().map(|value| (value, self.get(value))).collect();
        let mut copy = inst.clone();
        copy.map_uses(&|value| reads[&value]);
        for edge in copy.all_edges_mut() {
            edge.block = self.numbers[edge.block.0 as usize];
        }
        // `array_reads` left the stores that never throw.
        let is_store = matches!(inst.op, Op::StoreElem { .. } | Op::ArrayPush { .. });
        if copy.unwind.is_none() && !is_store && self.source.module.can_throw(inst) {
            copy.unwind = self.uncaught();
        }
        copy.result = inst.result.map(|value| self.values[value.0 as usize]);
        self.body.push_inst(copy);
        if let Some(value) = inst.result {
            self.keep(value);
        }
    }

    /// Stops at the next point, which is `op`.
    fn stop(&mut self, op: &Op) {
        let Some(waits) = &mut self.waits else { return self.give(op) };
        let (object, slots, name) = (waits.object, waits.slots, waits.name);
        let points = waits.points;
        let point = &points[waits.next];
        waits.next += 1;
        let number = i64::from(index(waits.next));
        self.save(point, slots, object);
        let number = self.body.emit(Op::Iconst { ty: Type::I32, value: number }, Type::I32);
        self.body.effect(Op::StoreField { object, field: STATE, value: number, barrier: false });
        match op {
            Op::Suspend { promise, .. } => {
                let promise = self.get(*promise);
                let uncaught = self.uncaught().map(|edge| edge.block);
                let handler = std::mem::replace(&mut self.body.handler, uncaught);
                self.body.effect(Op::PromiseWait { promise, state: object, resume: name.to_owned() });
                self.body.handler = handler;
                self.leave();
            }
            Op::Yield { value, tell, .. } => {
                let value = self.get(*value);
                let given = if let Some(tell) = tell {
                    let closure = self.get(*tell);
                    self.body.effect(Op::CallIndirect { closure, args: vec![value] });
                    None
                } else {
                    Some(value)
                };
                self.body.end(Op::Return(given));
            }
            // The state says 0 there, and the code before it is not part of what goes on.
            _ => self.body.end(Op::Unreachable),
        }
    }

    /// Stores in the state `object` what is live after `point`.
    fn save(&mut self, point: &Point<'m>, slots: &Slots, object: Value) {
        for value in &point.live {
            if let Some(field) = slots.fields.get(value) {
                let barrier = self.source.module.is_collected(&self.source.types[value.0 as usize]);
                let value = self.get(*value);
                self.body.effect(Op::StoreField { object, field: *field, value, barrier });
            }
        }
    }

    /// Gives the function that goes on with a generator, at its `begin`. No path gets to the other points before it.
    fn give(&mut self, op: &Op) {
        let Some((point, slots, state, next)) = self.starts.filter(|_| matches!(op, Op::Begin { .. })) else {
            return self.body.end(Op::Unreachable);
        };
        let alloc = Op::Alloc { region: self.source.regions.state, ty: state.clone(), capacity: None };
        let object = self.body.emit(alloc, state.clone());
        self.save(point, slots, object);
        let made = Op::MakeClosure { function: next.to_owned(), env: Some(object) };
        let given = self.body.emit(made, self.source.function.ret.clone());
        self.body.end(Op::Return(Some(given)));
    }

    /// Takes from the state `object` what is live after `point`.
    fn restore(&mut self, point: &Point<'m>, slots: &Slots, object: Value) {
        let constants = self.source.constants();
        for value in &point.live {
            let ty = self.source.ty(*value);
            let op = match (slots.fields.get(value), constants.get(value)) {
                (Some(field), _) => Op::LoadField { object, field: *field },
                (None, Some(constant)) => (*constant).clone(),
                (None, None) => continue,
            };
            let again = self.body.emit(op, ty);
            self.body.set(self.vars[value], again);
        }
    }

    /// Goes on with a generator from `point` with the arguments of the call.
    fn turn(&mut self, point: &Point<'m>, waits: &Waits<'c, 'm>) {
        let object = waits.object;
        self.restore(point, waits.slots, object);
        let given = waits.given.clone().unwrap_or_else(|| {
            let fields = (FIRST_ARGUMENT..).zip(&waits.slots.arguments);
            fields.map(|(field, ty)| self.body.emit(Op::LoadField { object, field }, ty.clone())).collect()
        });
        let then = self.edge(point.then, given);
        self.body.end(Op::Jump(then));
    }

    /// Goes on from `point` with the value or the error of `promise`.
    fn resume(&mut self, point: &Point<'m>, promise: Value, waits: &Waits<'c, 'm>) {
        self.restore(point, waits.slots, waits.object);
        let of = self.source.ty(promise);
        let promise = self.get(promise);
        let state = self.body.emit(Op::Unary { op: UnaryOp::PromiseState, arg: promise }, Type::I32);
        let rejected = self.body.emit(Op::Iconst { ty: Type::I32, value: REJECTED }, Type::I32);
        let is_rejected = self.body.emit(Op::Icmp { cond: IntCond::Eq, args: [state, rejected] }, Type::I1);
        let (bad, good) = (self.body.block(), self.body.block());
        self.body.branch(is_rejected, bad, good);
        self.body.go_to(good);
        let value = match of {
            Type::Promise(ty) if *ty != Type::Void => {
                // A promise shown as another may hold a value that is none of its own: `promise_reads` keeps the edge
                // there.
                let unwind = match point.unwind {
                    Some(edge) => Some(self.edge(edge, Vec::new())),
                    None => self.uncaught(),
                };
                let value = self.body.new_value(*ty);
                let op = Op::Unary { op: UnaryOp::PromiseValue, arg: promise };
                let (result, span) = (Some(value), self.body.span);
                self.body.push_inst(Inst { result, op, unwind, span });
                vec![value]
            }
            _ => Vec::new(),
        };
        let then = self.edge(point.then, value);
        self.body.end(Op::Jump(then));
        self.body.go_to(bad);
        let error = self.body.emit(Op::Unary { op: UnaryOp::PromiseReason, arg: promise }, Type::Ptr);
        let end = match (point.unwind, self.uncaught()) {
            (Some(edge), _) => Op::Jump(self.edge(edge, vec![error])),
            (None, Some(failed)) => Op::Jump(Edge { args: vec![error], ..failed }),
            (None, None) => Op::Throw(error),
        };
        self.body.end(end);
    }
}

/// The type of each value of `function`; `void` for those of the blocks that no path reaches.
pub(crate) fn types_of(module: &Module, function: &Function) -> Vec<Type> {
    let mut typing = Typing::new(module, function);
    for block in cfg::blocks_in_order(function) {
        for inst in &function.blocks[block].insts {
            let Some(value) = inst.result else { continue };
            let ty = typing.op(&inst.op);
            let ty = ty.unwrap_or_else(|error| panic!("`{}` has a value without a type: {error:?}", function.name));
            typing.define(value, ty);
        }
    }
    let results = function.blocks.iter().flat_map(|block| &block.insts).filter_map(|inst| inst.result);
    typing.into_types(results.max().map_or(0, |last| last.0 as usize + 1))
}

/// The values that `edge` needs: its arguments, and what its block reads and does not define.
pub(crate) fn entering(live: &[BTreeSet<Value>], edge: &Edge) -> Vec<Value> {
    live[edge.block.0 as usize].iter().chain(&edge.args).copied().collect()
}

/// The values each block of `function` reads, or lets a later block read, and does not define.
pub(crate) fn live_values(function: &Function) -> Vec<BTreeSet<Value>> {
    let mut live = vec![BTreeSet::new(); function.blocks.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (number, block) in function.blocks.iter().enumerate().rev() {
            let mut now = BTreeSet::new();
            for inst in block.insts.iter().rev() {
                if let Some(value) = inst.result {
                    now.remove(&value);
                }
                inst.each_use(|value| {
                    now.insert(value);
                });
                inst.each_edge(|edge| now.extend(&live[edge.block.0 as usize]));
            }
            for param in &block.params {
                now.remove(&param.value);
            }
            if now != live[number] {
                live[number] = now;
                changed = true;
            }
        }
    }
    live
}
