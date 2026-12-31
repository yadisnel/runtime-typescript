//! The functions of the language library with two versions: one for the calls of a request that ask for nothing longer,
//! and the usual one for the rest. With one, `filter` would make its array on the heap in every request as soon as one
//! caller in the program keeps what it gives.

use std::collections::{BTreeMap, BTreeSet};

use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::SymbolId;

use crate::escape::facts::holds_nothing;
use crate::escape::ops::{AllocationKind, Flow, Op};
use crate::escape::{Allocation, MAX_SIZE_COMPILED_TWICE};
use crate::model::{FunctionId, FunctionKind, Model, Node};
use crate::reach::Reach;

/// The folder of the modules whose functions have versions.
const LIBRARY: &str = "rt:lang/";

/// What the version for requests of each function is: the function has the usual one too.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForRequests {
    /// The functions with both versions.
    pub functions: BTreeSet<FunctionId>,
    /// The allocations of this version, as those of [`crate::escape::Escape::allocations`].
    pub allocations: BTreeMap<(Node, AllocationKind), Allocation>,
    /// The calls of those functions that run this version, each with whether the code it is in is of this version too.
    pub calls: BTreeSet<(bool, Node)>,
}

/// The identifiers of the versions for requests: they come after those of the functions, and each has the flow and the
/// graph of its function.
#[derive(Debug, Default)]
pub(super) struct Versions {
    count: usize,
    functions: Vec<FunctionId>,
    of: BTreeMap<FunctionId, usize>,
}

impl Versions {
    pub fn new(model: &Model<'_>, reach: &Reach, flows: &[Flow]) -> Self {
        let makers = makers(model);
        let has_two = |id: &FunctionId| makers.contains(id) && has_versions(model, &flows[*id], *id);
        let functions: Vec<FunctionId> = reach.functions.iter().copied().filter(has_two).collect();
        let count = flows.len();
        let of = functions.iter().enumerate().map(|(at, id)| (*id, count + at)).collect();
        Self { count, functions, of }
    }

    /// The function whose code `id` has.
    pub fn source(&self, id: usize) -> FunctionId {
        id.checked_sub(self.count).map_or(id, |at| self.functions[at])
    }

    /// The version for requests of `function`, when it has one.
    pub fn for_requests(&self, function: FunctionId) -> Option<usize> {
        self.of.get(&function).copied()
    }

    /// Whether `id` is a version for requests.
    pub fn is_for_requests(&self, id: usize) -> bool {
        id >= self.count
    }

    /// The functions that both versions of are among `run`.
    pub fn with_both(&self, run: impl Iterator<Item = usize>) -> BTreeSet<FunctionId> {
        let run: BTreeSet<usize> = run.collect();
        self.of.iter().filter(|(id, version)| run.contains(id) && run.contains(version)).map(|(id, _)| *id).collect()
    }

    /// `all`, one for each function, and after them those of the versions.
    pub fn extended<T: Clone>(&self, mut all: Vec<T>) -> Vec<T> {
        let more: Vec<T> = self.functions.iter().map(|id| all[*id].clone()).collect();
        all.extend(more);
        all
    }
}

/// The functions with a name that may give an object. A second version of one that only gives a text, as `String`, would
/// save the texts it makes on its way and no object, and that function has code for each shape of the program.
fn makers(model: &Model<'_>) -> BTreeSet<FunctionId> {
    let types = &model.program.types;
    let gives_object = |ty: TypeId| match types.get(ty) {
        Type::Object { calls, .. } => calls.iter().any(|call| !holds_nothing(model, Some(call.ret))),
        _ => false,
    };
    let of_symbol =
        |symbol: SymbolId| model.function_of(symbol).filter(|_| gives_object(model.program.symbols[symbol].ty));
    (0..model.program.symbols.len()).filter_map(of_symbol).collect()
}

/// Whether the function `id` has a version for requests: one of the language library that is small, makes something and
/// no function, and does not suspend.
fn has_versions(model: &Model<'_>, flow: &Flow, id: FunctionId) -> bool {
    let info = &model.functions[id];
    let is_plain = info.kind == FunctionKind::Function && info.class.is_none() && !info.is_async && !info.is_generator;
    let is_small = is_plain && info.size < MAX_SIZE_COMPILED_TWICE && !flow.sites.is_empty();
    let is_library = |id: &FunctionId| {
        let parent = &model.functions[*id];
        parent.kind == FunctionKind::Module && parent.name.starts_with(LIBRARY)
    };
    is_small
        && info.parent.as_ref().is_some_and(is_library)
        && !flow.ops.iter().any(|op| matches!(op, Op::Function(..)))
}
