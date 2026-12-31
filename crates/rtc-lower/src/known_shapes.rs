//! The questions about the shape of an object that the code before them has answered. The types of TypeScript do not
//! answer one, since a wider alias may leave another object in a place; what the values went through does: an object that
//! was just made, or one that a test on every path to here found to be of a shape. An object keeps its shape for ever.

use std::collections::{HashMap, HashSet};

use rtc_ir::cfg::Cfg;
use rtc_ir::inst::ConvertOp;
use rtc_ir::{Edge, Function, Inst, Module, Op, Type, Value};

use crate::inline::tidy;
use crate::known_members;

/// What a value is found by: two reads of the object in one union give one object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Value(Value),
    /// The member of a union.
    Payload(Value, u32),
}

/// A shape that an object has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Known {
    shape: u32,
    /// Whether it is of no subclass.
    is_exact: bool,
}

/// The shapes that each object may have, for those of which something is known.
type Facts = HashMap<Key, Vec<Known>>;

fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

/// The value of each question about a shape that the values before it answer.
fn answers(module: &Module, function: &Function) -> HashMap<Value, bool> {
    if !insts(function).any(|inst| matches!(inst.op, Op::InstanceOf { .. })) {
        return HashMap::new();
    }
    let walk = Walk::new(module, function);
    let states = walk.states();
    let mut answers = HashMap::new();
    for (block, facts) in states.into_iter().enumerate() {
        let Some(mut facts) = facts else { continue };
        for inst in &function.blocks[block].insts {
            if let (Op::InstanceOf { value, shape }, Some(result)) = (&inst.op, inst.result) {
                let known = facts.get(&walk.key(*value));
                answers.extend(known.and_then(|known| walk.is_of(known, *shape)).map(|answer| (result, answer)));
            }
            Walk::learn(inst, &mut facts);
        }
    }
    answers
}

/// Answers the questions of `function`, of `module`, about shapes and about the members of unions that the code before them
/// answers, and removes the paths that nothing takes. Whether there was one.
pub(crate) fn answer(module: &Module, function: &mut Function) -> bool {
    let mut answers = answers(module, function);
    answers.extend(known_members::answers(function));
    if answers.is_empty() {
        return false;
    }
    for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
        if let Some(answer) = inst.result.and_then(|result| answers.get(&result)) {
            inst.op = Op::Iconst { ty: Type::I1, value: i64::from(*answer) };
        }
        let taken = match &inst.op {
            Op::Branch { cond, then, otherwise } => {
                answers.get(cond).map(|answer| if *answer { then.clone() } else { otherwise.clone() })
            }
            _ => None,
        };
        if let Some(edge) = taken {
            inst.op = Op::Jump(edge);
        }
    }
    let used: HashSet<Value> = insts(function).flat_map(Inst::uses).collect();
    for block in &mut function.blocks {
        block
            .insts
            .retain(|inst| inst.result.is_none_or(|result| !answers.contains_key(&result) || used.contains(&result)));
    }
    tidy(function);
    if take_only_arguments(function) {
        tidy(function);
    }
    true
}

/// Puts the argument in the place of each parameter of a block that one edge alone goes to, so that what makes the value is
/// seen where it is used. Whether there was one.
fn take_only_arguments(function: &mut Function) -> bool {
    let mut incoming = vec![0_usize; function.blocks.len()];
    let mut plain: Vec<Option<Edge>> = vec![None; function.blocks.len()];
    for inst in insts(function) {
        for edge in inst.all_edges() {
            incoming[edge.block.0 as usize] += 1;
        }
        if matches!(inst.op, Op::Jump(_) | Op::Branch { .. } | Op::Switch { .. }) {
            for edge in inst.op.edges() {
                plain[edge.block.0 as usize] = Some(edge.clone());
            }
        }
    }
    let mut given: HashMap<Value, Value> = HashMap::new();
    let mut emptied = HashSet::new();
    for (at, block) in function.blocks.iter_mut().enumerate().skip(1) {
        if let Some(edge) = plain[at].take().filter(|edge| incoming[at] == 1 && !edge.args.is_empty()) {
            given.extend(block.params.drain(..).map(|param| param.value).zip(edge.args));
            emptied.insert(edge.block);
        }
    }
    if given.is_empty() {
        return false;
    }
    let first =
        |value: Value| std::iter::successors(Some(value), |value| given.get(value).copied()).last().unwrap_or(value);
    for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
        for edge in inst.all_edges_mut() {
            if emptied.contains(&edge.block) {
                edge.args.clear();
            }
        }
        inst.map_uses(&first);
    }
    for local in &mut function.locals {
        local.value = first(local.value);
    }
    true
}

/// What the walks through a function need of it.
struct Walk<'f> {
    module: &'f Module,
    function: &'f Function,
    /// What finds each value that is another one seen in another way.
    keys: HashMap<Value, Key>,
    /// The questions, each with its object and the shape.
    questions: HashMap<Value, (Value, u32)>,
    order: Vec<usize>,
}

impl<'f> Walk<'f> {
    fn new(module: &'f Module, function: &'f Function) -> Self {
        let order = Cfg::new(function).blocks_in_order();
        let mut walk = Self { module, function, keys: HashMap::new(), questions: HashMap::new(), order };
        let mut unions = HashMap::new();
        for block in walk.order.clone() {
            for inst in &function.blocks[block].insts {
                let Some(result) = inst.result else { continue };
                match inst.op {
                    Op::Convert { op: ConvertOp::Cast, arg, .. } => {
                        walk.keys.insert(result, walk.key(arg));
                    }
                    Op::MakeUnion { value, member, .. } => {
                        unions.insert(result, (value, member));
                    }
                    Op::UnionPayload { value, member } => {
                        let made = unions.get(&value).filter(|(_, made)| *made == member);
                        let key = made.map_or(Key::Payload(value, member), |(value, _)| walk.key(*value));
                        walk.keys.insert(result, key);
                    }
                    Op::InstanceOf { value, shape } => {
                        walk.questions.insert(result, (value, shape));
                    }
                    _ => {}
                }
            }
        }
        walk
    }

    fn key(&self, value: Value) -> Key {
        self.keys.get(&value).copied().unwrap_or(Key::Value(value))
    }

    /// What is known at the start of each block; none for one that nothing reaches.
    fn states(&self) -> Vec<Option<Facts>> {
        let mut states: Vec<Option<Facts>> = vec![None; self.function.blocks.len()];
        states[0] = Some(Facts::new());
        let mut changed = true;
        while changed {
            changed = false;
            for &block in &self.order {
                let Some(start) = states[block].clone() else { continue };
                let mut facts = start.clone();
                for inst in &self.function.blocks[block].insts {
                    // The block of an error gets what was known before the code that throws.
                    if let Some(unwind) = &inst.unwind {
                        changed |= join(&mut states[unwind.block.0 as usize], start.clone());
                    }
                    Self::learn(inst, &mut facts);
                    for (edge, facts) in self.leaving(&inst.op, &facts) {
                        changed |= join(&mut states[edge.block.0 as usize], facts);
                    }
                }
            }
        }
        states
    }

    /// Adds what `inst` tells of the object that it gives.
    fn learn(inst: &Inst, facts: &mut Facts) {
        let Some(result) = inst.result else { return };
        let known = match inst.op {
            Op::Alloc { ty: Type::Struct(shape), .. } => Known { shape, is_exact: true },
            Op::CheckedCast { shape, .. } => Known { shape, is_exact: false },
            _ => return,
        };
        facts.insert(Key::Value(result), vec![known]);
    }

    /// The edges of `op` that something may take, each with what is known there.
    fn leaving<'o>(&self, op: &'o Op, facts: &Facts) -> Vec<(&'o Edge, Facts)> {
        let asked = match op {
            Op::Branch { cond, .. } => self.questions.get(cond),
            _ => None,
        };
        let edges = op.edges().into_iter().enumerate();
        let told = edges.filter_map(|(at, edge)| {
            let mut told = facts.clone();
            if let Some((object, shape)) = asked {
                let key = self.key(*object);
                let found = self.narrowed(facts.get(&key), *shape, at == 0);
                if let Some(found) = found {
                    if found.is_empty() {
                        return None;
                    }
                    told.insert(key, found);
                }
            }
            let is_plain = matches!(op, Op::Jump(_) | Op::Branch { .. } | Op::Switch { .. });
            self.give(edge, is_plain, &mut told);
            Some((edge, told))
        });
        told.collect()
    }

    /// Says of the parameters of the block of `edge` what is known of its arguments.
    fn give(&self, edge: &Edge, is_plain: bool, facts: &mut Facts) {
        let params = &self.function.blocks[edge.block.0 as usize].params;
        let known: Vec<Option<Vec<Known>>> = edge.args.iter().map(|arg| facts.get(&self.key(*arg)).cloned()).collect();
        facts.retain(|key, _| {
            let (Key::Value(value) | Key::Payload(value, _)) = key;
            params.iter().all(|param| param.value != *value)
        });
        if is_plain {
            let given = params.iter().zip(known);
            facts.extend(given.filter_map(|(param, known)| Some((Key::Value(param.value), known?))));
        }
    }

    /// The shapes that an object of one of `known` may have once it said whether it is of `shape`; none when nothing is
    /// known of it.
    fn narrowed(&self, known: Option<&Vec<Known>>, shape: u32, is_one: bool) -> Option<Vec<Known>> {
        let Some(known) = known else {
            return is_one.then(|| vec![Known { shape, is_exact: false }]);
        };
        let left = known.iter().filter_map(|one| match (self.is_of(&[*one], shape), is_one) {
            (Some(answer), _) => (answer == is_one).then_some(*one),
            (None, true) if self.extends(shape, one.shape) => Some(Known { shape, is_exact: false }),
            (None, _) => Some(*one),
        });
        Some(left.collect())
    }

    /// Whether an object of one of `known` is of `shape`, when all of them say the same.
    fn is_of(&self, known: &[Known], shape: u32) -> Option<bool> {
        let mut answers = known.iter().map(|one| {
            if self.extends(one.shape, shape) {
                Some(true)
            } else if self.may_be_one(one.shape, shape) || (!one.is_exact && self.extends(shape, one.shape)) {
                None
            } else {
                Some(false)
            }
        });
        let first = answers.next()??;
        answers.all(|answer| answer == Some(first)).then_some(first)
    }

    /// Whether the shape `one` is `other` or a subclass of it.
    fn extends(&self, one: u32, other: u32) -> bool {
        let above = |shape: &u32| self.module.shapes[*shape as usize].extends;
        std::iter::successors(Some(one), above).any(|shape| shape == other)
    }

    /// Whether two shapes may be one type of the program: a tuple may be shown as another one, and a module may have a
    /// shape twice.
    fn may_be_one(&self, one: u32, other: u32) -> bool {
        let name = |shape: u32| &*self.module.shapes[shape as usize].name;
        name(one) == name(other) || name(one).starts_with('@') || name(other).starts_with('@')
    }
}

/// Leaves in `state` what holds in it and in `facts`; whether it changed.
fn join(state: &mut Option<Facts>, facts: Facts) -> bool {
    let Some(state) = state else {
        *state = Some(facts);
        return true;
    };
    let mut changed = false;
    state.retain(|key, known| {
        let Some(others) = facts.get(key) else {
            changed = true;
            return false;
        };
        for other in others {
            if !known.contains(other) {
                known.push(*other);
                changed = true;
            }
        }
        true
    });
    changed
}
