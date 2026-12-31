//! The walk that finds what the code before each place of a function tells of some values, to answer the questions about
//! them. It keeps facts only of the values that a question may learn something of: the ones it asks about and, when one of
//! them is a parameter of a block, what the edges to the block give it.

use std::hash::Hash;

use rtc_ir::{Edge, Function, Inst, Op, Param, Value};
use rtc_types::fast_hash::{Map, Set};

/// What a value is found by.
pub(crate) trait Name: Copy + Eq + Hash {
    /// The value, and whether the name is of the whole value and not of a part of it.
    fn value(self) -> (Value, bool);
}

impl Name for Value {
    fn value(self) -> (Value, bool) {
        (self, true)
    }
}

/// What is known of a value.
pub(crate) trait Known: Clone {
    /// Leaves what holds of this and of `other`; whether it changed.
    fn join(&mut self, other: &Self) -> bool;
}

/// What is known at a place. A value that is not there may be anything.
pub(crate) type Facts<N, K> = Map<N, K>;

/// An edge that something may take.
pub(crate) struct Leaving<'o, N, K> {
    pub edge: &'o Edge,
    /// Whether the parameters of its block are its arguments: a block that something goes on with later gets others.
    pub is_plain: bool,
    /// What taking it tells.
    pub told: Option<(N, K)>,
}

/// What some questions know at a place.
type Of<Q> = Facts<<Q as Questions>::Name, <Q as Questions>::Known>;

/// An edge with what some questions know of taking it.
type LeavingOf<'o, Q> = Leaving<'o, <Q as Questions>::Name, <Q as Questions>::Known>;

/// The questions of a function about some of its values.
pub(crate) trait Questions {
    type Name: Name;
    type Known: Known;

    /// The values that they may learn something of.
    fn asked(&self) -> &Set<Self::Name>;

    /// What finds `value`.
    fn name(&self, value: Value) -> Self::Name;

    /// Adds what `inst` tells of the value that it gives.
    fn learn(&self, _inst: &Inst, _facts: &mut Facts<Self::Name, Self::Known>) {}

    /// The edges of `op` that something may take where `facts` holds.
    fn leaving<'o>(
        &self,
        op: &'o Op,
        facts: &Facts<Self::Name, Self::Known>,
    ) -> Vec<Leaving<'o, Self::Name, Self::Known>>;
}

/// The values that lead to `asked` in `function`, and whether an edge gives one of them its value.
pub(crate) fn leading<N: Name>(
    function: &Function,
    asked: impl Iterator<Item = N>,
    name: impl Fn(Value) -> N,
) -> (Set<N>, bool) {
    let mut all: Set<N> = asked.collect();
    let mut given: Map<Value, Vec<Value>> = Map::default();
    for inst in function.blocks.iter().flat_map(|block| &block.insts).filter(|inst| inst.op.is_terminator()) {
        for edge in inst.op.edges() {
            for (param, arg) in params(function, edge).iter().zip(&edge.args) {
                given.entry(param.value).or_default().push(*arg);
            }
        }
    }
    let mut pending: Vec<N> = all.iter().copied().collect();
    let mut is_given = false;
    while let Some(next) = pending.pop() {
        let (value, is_whole) = next.value();
        let Some(args) = given.get(&value).filter(|_| is_whole) else { continue };
        is_given = true;
        pending.extend(args.iter().map(|arg| name(*arg)).filter(|arg| all.insert(*arg)));
    }
    (all, is_given)
}

/// Whether something may answer a question of a function, seen in one walk of its code. An answer needs that something
/// tells of the value on every path to the question. One of those paths goes through the blocks in their order, so what
/// tells is before the question in that order.
#[derive(Debug)]
pub(crate) struct Chances<N> {
    /// The values that the code so far told something of.
    told: Set<N>,
    /// Whether a question came after something was told of its value.
    is_same: bool,
    /// Whether a question came after something was told of any value: an edge may give it to the one of the question.
    is_any: bool,
}

impl<N> Default for Chances<N> {
    fn default() -> Self {
        Self { told: Set::default(), is_same: false, is_any: false }
    }
}

impl<N: Name> Chances<N> {
    /// The code tells something of `name`.
    pub fn tell(&mut self, name: N) {
        self.told.insert(name);
    }

    /// The code asks about `name`.
    pub fn ask(&mut self, name: N) {
        self.is_any |= !self.told.is_empty();
        self.is_same |= self.told.contains(&name);
    }

    /// Whether some question may have an answer when edges give their values to those asked about.
    pub const fn with_edges(&self) -> bool {
        self.is_any
    }

    /// Whether some question may have an answer; `is_given` says whether an edge gives its value to one asked about.
    pub const fn may_answer(&self, is_given: bool) -> bool {
        self.is_same || (self.is_any && is_given)
    }
}

fn params<'f>(function: &'f Function, edge: &Edge) -> &'f [Param] {
    &function.blocks[edge.block.0 as usize].params
}

/// What is known at the start of each block of `function`, for its `questions`; none for one that nothing reaches. `order`
/// has the blocks, each after those that dominate it.
pub(crate) fn states<Q: Questions>(questions: &Q, function: &Function, order: &[usize]) -> Vec<Option<Of<Q>>> {
    let mut states: Vec<Option<Of<Q>>> = vec![None; function.blocks.len()];
    let mut is_pending = vec![false; function.blocks.len()];
    states[0] = Some(Facts::default());
    is_pending[0] = true;
    while is_pending.contains(&true) {
        for &block in order {
            if !std::mem::take(&mut is_pending[block]) {
                continue;
            }
            let Some(mut facts) = states[block].clone() else { continue };
            let mut go = |taken: &LeavingOf<'_, Q>, facts: &Of<Q>| {
                let to = taken.edge.block.0 as usize;
                is_pending[to] |= join(questions, &mut states[to], params(function, taken.edge), (taken, facts));
            };
            // The block of an error gets what was known before the code that throws.
            let mut caught = None;
            for unwind in function.blocks[block].insts.iter().filter_map(|inst| inst.unwind.as_ref()) {
                if caught != Some(unwind.block) {
                    go(&Leaving { edge: unwind, is_plain: false, told: None }, &facts);
                    caught = Some(unwind.block);
                }
            }
            for inst in &function.blocks[block].insts {
                questions.learn(inst, &mut facts);
                for taken in questions.leaving(&inst.op, &facts) {
                    go(&taken, &facts);
                }
            }
        }
    }
    states
}

/// Leaves in `state` what holds in it and in `facts` once `taken` is, an edge to a block with `params`; whether it changed.
fn join<Q: Questions>(
    questions: &Q,
    state: &mut Option<Of<Q>>,
    params: &[Param],
    (taken, facts): (&LeavingOf<'_, Q>, &Of<Q>),
) -> bool {
    let known = |name: Q::Name| {
        let told = taken.told.as_ref().filter(|(told, _)| *told == name);
        told.map(|(_, known)| known).or_else(|| facts.get(&name))
    };
    let arriving = |name: Q::Name| {
        let (value, is_whole) = name.value();
        let Some(place) = params.iter().position(|param| param.value == value) else { return known(name) };
        let arg = taken.edge.args.get(place).filter(|_| taken.is_plain && is_whole)?;
        known(questions.name(*arg))
    };
    let Some(state) = state else {
        let told = taken.told.iter().map(|(name, _)| *name);
        let given = params.iter().map(|param| questions.name(param.value));
        let names = told.chain(given).filter(|name| questions.asked().contains(name)).chain(facts.keys().copied());
        *state = Some(names.filter_map(|name| Some((name, arriving(name)?.clone()))).collect());
        return true;
    };
    let mut changed = false;
    state.retain(|name, known| {
        let Some(other) = arriving(*name) else {
            changed = true;
            return false;
        };
        changed |= known.join(other);
        true
    });
    changed
}
