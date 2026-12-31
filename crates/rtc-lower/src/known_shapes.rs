//! The questions about the shape of an object that the code before them has answered. The types of TypeScript do not
//! answer one, since a wider alias may leave another object in a place; what the values went through does: an object that
//! was just made, or one that a test on every path to here found to be of a shape. An object keeps its shape for ever.

use rtc_ir::cfg;
use rtc_ir::inst::{ConvertOp, UnaryOp};
use rtc_ir::{Edge, Function, Inst, Module, Op, Type, Value};
use rtc_types::fast_hash::{Map, Set};

use crate::asked::{self, Chances, Leaving, Name, Questions};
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

/// What a question asks of an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked<'f> {
    /// Whether it is of the shape.
    Is(u32),
    /// The place of its shape in a list.
    Place(&'f [u32]),
}

/// The shapes that each object may have, for those of which something is known.
type Facts = asked::Facts<Key, Vec<Known>>;

impl Name for Key {
    fn value(self) -> (Value, bool) {
        match self {
            Self::Value(value) => (value, true),
            Self::Payload(value, _) => (value, false),
        }
    }
}

impl asked::Known for Vec<Known> {
    fn join(&mut self, other: &Self) -> bool {
        let known = self.len();
        for one in other {
            if !self.contains(one) {
                self.push(*one);
            }
        }
        self.len() > known
    }
}

fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

/// The value of each question about a shape that the values before it answer: whether an object is of it, or the place of
/// its shape in a list.
fn answers(module: &Module, function: &Function, order: &[usize]) -> Map<Value, i64> {
    let Some(walk) = Walk::new(module, function, order) else { return Map::default() };
    let states = asked::states(&walk, function, order);
    let mut answers = Map::default();
    for (block, facts) in states.into_iter().enumerate() {
        let Some(mut facts) = facts else { continue };
        for inst in &function.blocks[block].insts {
            let question = inst.result.and_then(|result| Some((result, walk.questions.get(&result)?)));
            if let Some((result, (value, asked))) = question {
                let known = facts.get(&walk.key(*value));
                answers.extend(known.and_then(|known| walk.answer(known, asked)).map(|answer| (result, answer)));
            }
            walk.learn(inst, &mut facts);
        }
    }
    answers
}

/// The value of each question of `function`, of `module`, about shapes and about the members of unions that the code before
/// it answers: 1 for yes, 0 for no, and the place for one in a list.
pub(crate) fn answered(module: &Module, function: &Function) -> Map<Value, i64> {
    let asks_shapes = insts(function).any(|inst| matches!(inst.op, Op::InstanceOf { .. } | Op::ShapeIndex { .. }));
    let asks_members = insts(function).any(|inst| matches!(inst.op, Op::Unary { op: UnaryOp::UnionTag, .. }));
    if !asks_shapes && !asks_members {
        return Map::default();
    }
    let order = cfg::blocks_in_order(function);
    let mut answers = if asks_shapes { answers(module, function, &order) } else { Map::default() };
    if asks_members {
        let of_members = known_members::answers(function, &order);
        answers.extend(of_members.into_iter().map(|(value, answer)| (value, i64::from(answer))));
    }
    answers
}

/// Puts `answers` in the place of the questions of `function`, and removes the paths that nothing takes. Whether there was
/// one.
pub(crate) fn answer(function: &mut Function, answers: &Map<Value, i64>) -> bool {
    if answers.is_empty() {
        return false;
    }
    for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
        if let Some(answer) = inst.result.and_then(|result| answers.get(&result)) {
            let ty = if matches!(inst.op, Op::ShapeIndex { .. }) { Type::I32 } else { Type::I1 };
            inst.op = Op::Iconst { ty, value: *answer };
        }
        let taken = match &inst.op {
            Op::Branch { cond, then, otherwise } => {
                answers.get(cond).map(|answer| if *answer != 0 { then.clone() } else { otherwise.clone() })
            }
            Op::Switch { value, default, cases } => answers.get(value).map(|answer| {
                let case = cases.iter().find(|(case, _)| case == answer);
                case.map_or(default, |(_, edge)| edge).clone()
            }),
            _ => None,
        };
        if let Some(edge) = taken {
            inst.op = Op::Jump(edge);
        }
    }
    let mut used: Set<Value> = Set::default();
    for inst in insts(function) {
        inst.each_use(|value| {
            used.insert(value);
        });
    }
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
    let mut given: Map<Value, Value> = Map::default();
    let mut emptied = Set::default();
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
    /// What finds each value that is another one seen in another way.
    keys: Map<Value, Key>,
    /// The questions, each with its object.
    questions: Map<Value, (Value, Asked<'f>)>,
    /// The objects that a question may learn something of.
    asked: Set<Key>,
}

impl<'f> Walk<'f> {
    /// What the walks need; none when nothing may answer a question: an object that the function makes or casts, or another
    /// question about the same object.
    fn new(module: &'f Module, function: &'f Function, order: &[usize]) -> Option<Self> {
        let mut walk = Self { module, keys: Map::default(), questions: Map::default(), asked: Set::default() };
        let mut chances = Chances::default();
        let mut unions = Map::default();
        for block in order {
            for inst in &function.blocks[*block].insts {
                if let Op::Branch { cond: value, .. } | Op::Switch { value, .. } = &inst.op
                    && let Some((object, _)) = walk.questions.get(value)
                {
                    chances.tell(walk.key(*object));
                }
                let Some(result) = inst.result else { continue };
                match &inst.op {
                    Op::Alloc { ty: Type::Struct(_), .. } | Op::CheckedCast { .. } => chances.tell(Key::Value(result)),
                    &Op::Convert { op: ConvertOp::Cast, arg, .. } => {
                        walk.keys.insert(result, walk.key(arg));
                    }
                    &Op::MakeUnion { value, member, .. } => {
                        unions.insert(result, (value, member));
                    }
                    &Op::UnionPayload { value, member } => {
                        let made = unions.get(&value).filter(|(_, made)| *made == member);
                        let key = made.map_or(Key::Payload(value, member), |(value, _)| walk.key(*value));
                        walk.keys.insert(result, key);
                    }
                    &Op::InstanceOf { value, shape } => {
                        chances.ask(walk.key(value));
                        walk.questions.insert(result, (value, Asked::Is(shape)));
                    }
                    Op::ShapeIndex { value, shapes } => {
                        chances.ask(walk.key(*value));
                        walk.questions.insert(result, (*value, Asked::Place(shapes)));
                    }
                    _ => {}
                }
            }
        }
        if !chances.with_edges() {
            return None;
        }
        let objects = walk.questions.values().map(|(object, _)| walk.key(*object));
        let (asked, is_given) = asked::leading(function, objects, |value| walk.key(value));
        walk.asked = asked;
        chances.may_answer(is_given).then_some(walk)
    }

    fn key(&self, value: Value) -> Key {
        self.keys.get(&value).copied().unwrap_or(Key::Value(value))
    }

    /// The object that `inst` gives with its shape, when it tells it and a question may read it.
    fn told(&self, inst: &Inst) -> Option<(Key, Known)> {
        let known = match inst.op {
            Op::Alloc { ty: Type::Struct(shape), .. } => Known { shape, is_exact: true },
            Op::CheckedCast { shape, .. } => Known { shape, is_exact: false },
            _ => return None,
        };
        let object = Key::Value(inst.result?);
        self.asked.contains(&object).then_some((object, known))
    }

    /// The answer to `asked` for an object of one of `known`, when they all give the same.
    fn answer(&self, known: &[Known], asked: &Asked<'_>) -> Option<i64> {
        match asked {
            Asked::Is(shape) => self.is_of(known, *shape).map(i64::from),
            Asked::Place(shapes) => {
                for (place, shape) in (0..).zip(*shapes) {
                    if self.is_of(known, *shape)? {
                        return Some(place);
                    }
                }
                i64::try_from(shapes.len()).ok()
            }
        }
    }

    /// The shapes that an object of one of `known` may have on the edge `at` of `op`, which goes by what `asked` gives;
    /// none when nothing is known of it.
    fn on_edge(&self, known: Option<&Vec<Known>>, asked: Asked<'_>, (op, at): (&Op, usize)) -> Option<Vec<Known>> {
        match (asked, op) {
            (Asked::Is(shape), Op::Branch { .. }) => self.narrowed(known, shape, at == 0),
            (Asked::Place(shapes), Op::Switch { cases, .. }) => {
                // The first edge is the one of the objects of no shape of the list.
                let place = at.checked_sub(1).map_or(Ok(shapes.len()), |case| usize::try_from(cases[case].0)).ok()?;
                let mut known = known.cloned();
                for before in shapes.iter().take(place) {
                    known = self.narrowed(known.as_ref(), *before, false);
                }
                match shapes.get(place) {
                    Some(shape) => self.narrowed(known.as_ref(), *shape, true),
                    None => known,
                }
            }
            _ => known.cloned(),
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

impl Questions for Walk<'_> {
    type Name = Key;
    type Known = Vec<Known>;

    fn asked(&self) -> &Set<Key> {
        &self.asked
    }

    fn name(&self, value: Value) -> Key {
        self.key(value)
    }

    fn learn(&self, inst: &Inst, facts: &mut Facts) {
        facts.extend(self.told(inst).map(|(object, known)| (object, vec![known])));
    }

    fn leaving<'o>(&self, op: &'o Op, facts: &Facts) -> Vec<Leaving<'o, Key, Vec<Known>>> {
        let asked = match op {
            Op::Branch { cond, .. } => self.questions.get(cond),
            Op::Switch { value, .. } => self.questions.get(value),
            _ => None,
        };
        let is_plain = matches!(op, Op::Jump(_) | Op::Branch { .. } | Op::Switch { .. });
        let edges = op.edges().into_iter().enumerate();
        let taken = edges.filter_map(|(at, edge)| {
            let told = asked.and_then(|(object, asked)| {
                let key = self.key(*object);
                Some((key, self.on_edge(facts.get(&key), *asked, (op, at))?))
            });
            let is_possible = told.as_ref().is_none_or(|(_, known)| !known.is_empty());
            is_possible.then_some(Leaving { edge, is_plain, told })
        });
        taken.collect()
    }
}
