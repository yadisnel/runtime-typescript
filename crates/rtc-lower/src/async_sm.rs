//! The state machines of the `async` functions (009 FR-004). It runs after every other lowering and sees plain control
//! flow: a function with `suspend` points becomes one that allocates its state and starts it, and another that goes on
//! from the point the state says. The state holds the promise and the values that are live across a suspension.

use std::collections::{BTreeMap, BTreeSet};

use rtc_ir::cfg::Cfg;
use rtc_ir::inst::{ConvertOp, IntCond, UnaryOp};
use rtc_ir::regions::Regions;
use rtc_ir::typing::Typing;
use rtc_ir::{BlockId, Edge, Field, Function, Inst, Module, Op, Program, Shape, Suspends, Type, Value};

use crate::body::{Body, Var};
use crate::locals::{Named, Origin};
use crate::ssa::index;

/// The fields every state starts with: the number of the point to go on from, 0 at the start, and the promise.
const STATE: u32 = 0;
const PROMISE: u32 = 1;
/// The first field that holds a value of the function.
const FIRST_SLOT: usize = 2;
/// The state of a promise that was rejected (010).
const REJECTED: i64 = 2;

/// Replaces every `async` function of `program`, and the reads of arrays and of promises shown as others.
///
/// # Panics
///
/// When a function reads a value that a path to it does not define: the verifier refuses it.
pub fn split(program: &mut Program) {
    crate::array_reads::change(program);
    for module in &mut program.modules {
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
    }
    crate::promise_reads::change(program);
}

/// What an `async` function becomes.
struct Parts {
    functions: Vec<Function>,
    /// The shape of the state; none for a function that never waits.
    shape: Option<Shape>,
}

/// A point where the function waits.
struct Point<'m> {
    promise: Value,
    then: &'m Edge,
    unwind: Option<&'m Edge>,
    /// The values it goes on with, the promise among them.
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
    /// The values each block reads, or lets a later one read, that it does not define.
    live: Vec<BTreeSet<Value>>,
}

impl<'m> Source<'m> {
    fn new(module: &'m Module, function: &'m Function, regions: Suspends) -> Self {
        let result = if let Type::Promise(value) = &function.ret { (**value).clone() } else { Type::Void };
        Self { module, function, regions, types: types_of(module, function), result, live: live_values(function) }
    }

    fn ty(&self, value: Value) -> Type {
        self.types[value.0 as usize].clone()
    }

    fn insts(&self) -> impl Iterator<Item = &'m Inst> {
        self.function.blocks.iter().flat_map(|block| &block.insts)
    }

    /// The points where it waits, in the order of its text.
    fn points(&self) -> Vec<Point<'m>> {
        let suspends = self.insts().filter_map(|inst| match &inst.op {
            Op::Suspend { promise, then } => Some((*promise, then, inst.unwind.as_ref())),
            _ => None,
        });
        let point = |(promise, then, unwind): (Value, &'m Edge, Option<&'m Edge>)| {
            let mut live = BTreeSet::from([promise]);
            live.extend([Some(then), unwind].into_iter().flatten().flat_map(|e| entering(&self.live, e)));
            Point { promise, then, unwind, live }
        };
        suspends.map(point).collect()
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
        let functions = vec![self.start(&state, &slots, &resume), self.resumed(&state, &slots, &points, &resume)];
        Parts { functions, shape: Some(slots.shape(self)) }
    }

    /// A function that never waits: its promise is settled when it returns.
    fn straight(&self) -> Function {
        let mut body = Body::new(self.function.span);
        let params: Vec<Value> = self.function.params.iter().map(|p| body.param(p.ty.clone())).collect();
        let op = Op::PromiseNew { region: self.regions.promise, ty: self.result.clone() };
        let promise = body.emit(op, self.function.ret.clone());
        let mut copy = Copy::new(self, body, Promise::Value(promise), &[]);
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
        let op = Op::PromiseNew { region: self.regions.promise, ty: self.result.clone() };
        let promise = body.emit(op, self.function.ret.clone());
        body.effect(Op::StoreField { object, field: PROMISE, value: promise, barrier: true });
        for (param, value) in self.function.params.iter().zip(params) {
            if let Some(field) = slots.fields.get(&param.value) {
                let barrier = self.module.is_collected(&param.ty);
                body.effect(Op::StoreField { object, field: *field, value, barrier });
            }
        }
        body.effect(Op::Call { function: resume.to_owned(), args: vec![object] });
        body.end(Op::Return(Some(promise)));
        let copy = Copy::new(self, body, Promise::Value(promise), &[]);
        self.finished(copy, self.function.name.clone(), self.function.ret.clone())
    }

    /// The function that goes on from the point of the state.
    fn resumed(&self, state: &Type, slots: &Slots, points: &[Point<'m>], name: &str) -> Function {
        let mut body = Body::new(self.function.span);
        let object = body.param(state.clone());
        let mut copy = Copy::new(self, body, Promise::Field(object), points);
        let begin = copy.body.block();
        let resumes: Vec<BlockId> = points.iter().map(|_| copy.body.block()).collect();
        let at = copy.body.emit(Op::LoadField { object, field: STATE }, Type::I32);
        let cases = (1..).zip(&resumes).map(|(number, block)| (number, crate::body::to(*block))).collect();
        copy.body.end(Op::Switch { value: at, default: crate::body::to(begin), cases });
        copy.body.go_to(begin);
        for param in &self.function.params {
            if let Some(field) = slots.fields.get(&param.value) {
                let value = copy.values[param.value.0 as usize];
                copy.body.define(value, Op::LoadField { object, field: *field });
                copy.keep(param.value);
            }
        }
        copy.body.jump(copy.numbers[0]);
        for (point, block) in points.iter().zip(resumes) {
            copy.body.go_to(block);
            copy.resume(point, slots, object);
        }
        copy.waits = Some(Waits { object, slots, points, name, next: 0 });
        copy.blocks();
        self.finished(copy, name.to_owned(), Type::Void)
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
    types: Vec<Type>,
}

impl Slots {
    fn new(source: &Source<'_>, points: &[Point<'_>]) -> Self {
        let constants = source.constants();
        let mut together: Vec<BTreeSet<Value>> = points.iter().map(|point| point.live.clone()).collect();
        together.push(source.live[0].clone());
        for set in &mut together {
            set.retain(|value| !constants.contains_key(value));
        }
        let all: BTreeSet<Value> = together.iter().flatten().copied().collect();
        let mut out = Self { fields: BTreeMap::new(), types: Vec::new() };
        for value in all {
            let ty = source.ty(value);
            let sets = together.iter().filter(|set| set.contains(&value));
            let taken: BTreeSet<u32> = sets.flatten().filter_map(|other| out.fields.get(other)).copied().collect();
            let slot = |slot: &usize| index(slot + FIRST_SLOT);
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
        let first = [field("state".to_owned(), Type::I32), field("promise".to_owned(), source.function.ret.clone())];
        let rest = self.types.iter().enumerate().map(|(slot, ty)| field(format!("value{slot}"), ty.clone()));
        Shape {
            name: format!("{}.@state", source.function.name),
            extends: None,
            vtable: None,
            fields: first.into_iter().chain(rest).collect(),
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

/// What the copy needs to turn each `suspend` into a wait.
struct Waits<'c, 'm> {
    object: Value,
    slots: &'c Slots,
    points: &'c [Point<'m>],
    /// The function to go on with.
    name: &'c str,
    /// The number of the next `suspend`.
    next: usize,
}

/// The code of the function copied into another one.
struct Copy<'c, 'm> {
    source: &'c Source<'m>,
    body: Body,
    promise: Promise,
    /// The value that stands for each one.
    values: Vec<Value>,
    /// The variables of the values that a wait gives again.
    vars: BTreeMap<Value, Var>,
    /// The number of each block.
    numbers: Vec<BlockId>,
    /// The block that rejects the promise with the error it gets.
    failed: BlockId,
    waits: Option<Waits<'c, 'm>>,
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
    fn new(source: &'c Source<'m>, mut body: Body, promise: Promise, points: &[Point<'m>]) -> Self {
        let values = source.types.iter().map(|ty| body.new_value(ty.clone())).collect();
        let kept: BTreeSet<Value> = points.iter().flat_map(|point| &point.live).copied().collect();
        let vars = kept.into_iter().map(|value| (value, body.var(source.ty(value)))).collect();
        let numbers = source.function.blocks.iter().map(|_| body.block()).collect();
        let failed = body.block();
        Self { source, body, promise, values, vars, numbers, failed, waits: None }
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

    fn edge(&mut self, edge: &Edge, first: Option<Value>) -> Edge {
        let rest: Vec<Value> = edge.args.iter().map(|arg| self.get(*arg)).collect();
        Edge { block: self.numbers[edge.block.0 as usize], args: first.into_iter().chain(rest).collect() }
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
        let promise = self.own_promise();
        self.body.effect(Op::PromiseReject { promise, error });
        self.leave();
    }

    fn own_promise(&mut self) -> Value {
        match self.promise {
            Promise::Value(value) => value,
            Promise::Field(object) => {
                self.body.emit(Op::LoadField { object, field: PROMISE }, self.source.function.ret.clone())
            }
        }
    }

    /// Returns, its promise settled or waiting.
    fn leave(&mut self) {
        let value = match self.promise {
            Promise::Value(value) => Some(value),
            Promise::Field(_) => None,
        };
        self.body.end(Op::Return(value));
    }

    fn inst(&mut self, inst: &'m Inst) {
        match (&inst.op, &inst.unwind) {
            (Op::Suspend { .. }, _) => self.wait(),
            (Op::Return(value), _) => {
                let value = value.map(|value| self.get(value));
                let promise = self.own_promise();
                self.body.effect(Op::PromiseResolve { promise, value });
                self.leave();
            }
            (Op::PromiseOwn, _) => {
                let ty = self.source.function.ret.clone();
                let op = match self.promise {
                    Promise::Value(promise) => Op::Convert { op: ConvertOp::Cast, ty, arg: promise },
                    Promise::Field(object) => Op::LoadField { object, field: PROMISE },
                };
                let result = inst.result.map(|value| self.values[value.0 as usize]);
                self.body.push_inst(Inst { op, result, ..inst.clone() });
                if let Some(value) = inst.result {
                    self.keep(value);
                }
            }
            (Op::Throw(error), None) => {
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
            copy.unwind = Some(crate::body::to(self.failed));
        }
        copy.result = inst.result.map(|value| self.values[value.0 as usize]);
        self.body.push_inst(copy);
        if let Some(value) = inst.result {
            self.keep(value);
        }
    }

    /// Saves what is live in the state and leaves until the promise is settled.
    fn wait(&mut self) {
        let Some(waits) = &mut self.waits else { return };
        let (object, slots, name) = (waits.object, waits.slots, waits.name);
        let points = waits.points;
        let point = &points[waits.next];
        waits.next += 1;
        let number = i64::from(index(waits.next));
        for value in &point.live {
            if let Some(field) = slots.fields.get(value) {
                let barrier = self.source.module.is_collected(&self.source.types[value.0 as usize]);
                let value = self.get(*value);
                self.body.effect(Op::StoreField { object, field: *field, value, barrier });
            }
        }
        let number = self.body.emit(Op::Iconst { ty: Type::I32, value: number }, Type::I32);
        self.body.effect(Op::StoreField { object, field: STATE, value: number, barrier: false });
        let promise = self.get(point.promise);
        let handler = self.body.handler.replace(self.failed);
        self.body.effect(Op::PromiseWait { promise, state: object, resume: name.to_owned() });
        self.body.handler = handler;
        self.leave();
    }

    /// Goes on from `point`: takes what is live from the state, and the value or the error of the promise.
    fn resume(&mut self, point: &Point<'m>, slots: &Slots, object: Value) {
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
        let promise = self.get(point.promise);
        let state = self.body.emit(Op::Unary { op: UnaryOp::PromiseState, arg: promise }, Type::I32);
        let rejected = self.body.emit(Op::Iconst { ty: Type::I32, value: REJECTED }, Type::I32);
        let is_rejected = self.body.emit(Op::Icmp { cond: IntCond::Eq, args: [state, rejected] }, Type::I1);
        let (bad, good) = (self.body.block(), self.body.block());
        self.body.branch(is_rejected, bad, good);
        self.body.go_to(good);
        let value = match self.source.ty(point.promise) {
            Type::Promise(ty) if *ty != Type::Void => {
                // A promise shown as another may hold a value that is none of its own: `promise_reads` keeps the edge
                // there.
                let unwind = match point.unwind {
                    Some(edge) => self.edge(edge, None),
                    None => crate::body::to(self.failed),
                };
                let value = self.body.new_value(*ty);
                let op = Op::Unary { op: UnaryOp::PromiseValue, arg: promise };
                let (result, unwind, span) = (Some(value), Some(unwind), self.body.span);
                self.body.push_inst(Inst { result, op, unwind, js: None, span });
                Some(value)
            }
            _ => None,
        };
        let then = self.edge(point.then, value);
        self.body.end(Op::Jump(then));
        self.body.go_to(bad);
        let error = self.body.emit(Op::Unary { op: UnaryOp::PromiseReason, arg: promise }, Type::Ptr);
        let caught = match point.unwind {
            Some(edge) => self.edge(edge, Some(error)),
            None => Edge { block: self.failed, args: vec![error] },
        };
        self.body.end(Op::Jump(caught));
    }
}

/// The type of each value of `function`.
pub(crate) fn types_of(module: &Module, function: &Function) -> Vec<Type> {
    let mut typing = Typing::new(module, function);
    let mut types = BTreeMap::new();
    let of_blocks = function.blocks.iter().flat_map(|block| &block.params);
    types.extend(function.params.iter().chain(of_blocks).map(|param| (param.value, param.ty.clone())));
    for block in Cfg::new(function).blocks_in_order() {
        for inst in &function.blocks[block].insts {
            if let (Some(value), Ok(ty)) = (inst.result, typing.check(inst)) {
                typing.define(value, ty.clone());
                types.insert(value, ty);
            }
        }
    }
    let count = types.keys().last().map_or(0, |last| last.0 + 1);
    (0..count).map(|value| types.remove(&Value(value)).unwrap_or(Type::Void)).collect()
}

/// The values that `edge` needs: its arguments, and what its block reads and does not define.
fn entering(live: &[BTreeSet<Value>], edge: &Edge) -> Vec<Value> {
    live[edge.block.0 as usize].iter().chain(&edge.args).copied().collect()
}

/// The values each block of `function` reads, or lets a later block read, and does not define.
fn live_values(function: &Function) -> Vec<BTreeSet<Value>> {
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
                now.extend(inst.op.operands());
                now.extend(inst.all_edges().into_iter().flat_map(|edge| entering(&live, edge)));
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
