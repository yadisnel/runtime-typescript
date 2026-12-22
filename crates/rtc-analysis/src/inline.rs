//! Inlining decisions (008 FR-009, `contracts/inlining.md`), taken on the direct calls of [`crate::devirt`]: small
//! functions within a growth limit, functions called once, and the closures written as the argument of a function of
//! the library that calls them for each element.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rtc_swc::ast::Expr;

use crate::devirt::{Target, Targets};
use crate::model::{FunctionId, FunctionKind, Model, Node, callee_member, member_name, peel};
use crate::natives;
use crate::reach::{IMPLICIT_MEMBERS, Reach};
use crate::uses::{CallSite, MemberUseKind, NameUse, Uses};

/// The size under which a function is small.
pub const MAX_SMALL_SIZE: u32 = 40;
/// How many times its original size a function may take in small functions.
pub const MAX_GROWTH: u32 = 4;

/// Why a call is inlined or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Why {
    /// The function is small.
    Small,
    /// Nothing else calls it.
    CalledOnce,
    /// It is a closure a function of the library calls for each element, or that function.
    ClosureArgument,
    /// It calls itself, directly or through others.
    Recursive,
    /// It is an `async` function or a generator, which has a state of its own.
    Suspends,
    /// It is not small, and other calls use it.
    Large,
    /// Its caller has taken in all it may.
    Growth,
}

/// The decision taken for a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    /// The function called.
    pub function: FunctionId,
    /// Whether it is inlined.
    pub inline: bool,
    /// Why.
    pub why: Why,
}

/// The decisions, by the node of the call; for a closure argument, by the node of the closure.
pub type Inlining = BTreeMap<Node, Decision>;

/// Decides the calls of the functions `reach` found. `exports` are functions other code calls too.
#[must_use]
pub fn decide(model: &Model<'_>, reach: &Reach, targets: &Targets, exports: &BTreeSet<FunctionId>) -> Inlining {
    let callers: Vec<(FunctionId, &Uses<'_>)> = reach.functions.iter().map(|id| (*id, &model.uses[*id])).collect();
    let mut counts: HashMap<FunctionId, usize> = HashMap::new();
    let mut edges: BTreeMap<FunctionId, BTreeSet<FunctionId>> = BTreeMap::new();
    for (id, uses) in &callers {
        for call in &uses.calls {
            let called = targets.calls.get(&call.node).map(|d| d.target.functions()).unwrap_or_default();
            for function in &called {
                *counts.entry(*function).or_default() += 1;
            }
            edges.entry(*id).or_default().extend(called);
        }
        // A function written here runs, as far as recursion goes, when this one does.
        edges.entry(*id).or_default().extend(&uses.functions);
    }
    let used = used_otherwise(model, reach);
    let mut inlining = Inlining::new();
    for (id, uses) in callers {
        let mut budget = model.functions[id].size.saturating_mul(MAX_GROWTH);
        for call in &uses.calls {
            let takes_closure = closure_argument(model, id, call, targets, &mut inlining);
            let Some(Target::Direct(function)) = targets.calls.get(&call.node).map(|d| &d.target) else { continue };
            let info = &model.functions[*function];
            let once = counts.get(function) == Some(&1) && !used.contains(function) && !exports.contains(function);
            let (inline, why) = if info.is_async || info.is_generator {
                (false, Why::Suspends)
            } else if reaches(&edges, *function, *function) {
                (false, Why::Recursive)
            } else if once {
                (true, Why::CalledOnce)
            } else if takes_closure {
                (true, Why::ClosureArgument)
            } else if info.size >= MAX_SMALL_SIZE {
                (false, Why::Large)
            } else if info.size > budget {
                (false, Why::Growth)
            } else {
                budget -= info.size;
                (true, Why::Small)
            };
            inlining.insert(call.node, Decision { function: *function, inline, why });
        }
    }
    inlining
}

/// The functions something other than a call uses: a name or a member read, a JSX element, the language itself.
fn used_otherwise(model: &Model<'_>, reach: &Reach) -> BTreeSet<FunctionId> {
    let bindings = model.binding_uses.iter().filter(|(symbol, _)| reach.bindings.contains(symbol)).map(|(_, u)| u);
    let values = reach.functions.iter().map(|id| &model.uses[*id]).chain(bindings);
    let mut used: BTreeSet<FunctionId> = BTreeSet::new();
    let mut read: BTreeSet<&str> = BTreeSet::from(IMPLICIT_MEMBERS);
    for uses in values {
        let named = uses.names.iter().filter(|(_, how)| *how == NameUse::Value).map(|(symbol, _)| symbol);
        let exported = uses.members.iter().filter(|m| m.kind != MemberUseKind::Called);
        let symbols = named.chain(&uses.components).chain(exported.clone().filter_map(|m| m.export.as_ref()));
        used.extend(symbols.filter_map(|symbol| model.function_of(*symbol)));
        read.extend(exported.map(|m| m.name.as_str()));
    }
    // A method read as a value, or that the language calls by itself, has callers that are not counted.
    let is_read = |f: &FunctionId| {
        let info = &model.functions[*f];
        let is_named = read.contains(&*info.name) || info.name.starts_with("[Symbol.");
        info.class.is_some() && (is_named || (reach.reads_by_name && info.kind == FunctionKind::Getter))
    };
    used.extend(reach.functions.iter().filter(|f| is_read(f)));
    used
}

/// Whether `to` is called, through any number of calls, from `from`.
fn reaches(edges: &BTreeMap<FunctionId, BTreeSet<FunctionId>>, from: FunctionId, to: FunctionId) -> bool {
    let mut seen = BTreeSet::new();
    let mut pending: Vec<FunctionId> = vec![from];
    while let Some(id) = pending.pop() {
        for next in edges.get(&id).into_iter().flatten() {
            if *next == to {
                return true;
            }
            if seen.insert(*next) {
                pending.push(*next);
            }
        }
    }
    false
}

/// The closure written as the argument of a call of the library that calls it before it returns; whether it is inlined,
/// and then the function of the library is too: only its copy calls this closure.
fn closure_argument(
    model: &Model<'_>,
    id: FunctionId,
    call: &CallSite<'_>,
    targets: &Targets,
    inlining: &mut Inlining,
) -> bool {
    let (member, position) = match targets.calls.get(&call.node).map(|d| &d.target) {
        Some(Target::Native) => (call.callee().and_then(callee_member).and_then(|m| member_name(&m.prop)), 0),
        // A function of the language core takes the value it is a member of first.
        Some(Target::Direct(function)) => (model.core_member(*function).map(str::to_owned), 1),
        _ => return false,
    };
    let known = member.and_then(|name| natives::method(&name)).and_then(|native| native.callback);
    if known.is_none_or(|callback| callback == natives::Callback::Settled) {
        return false;
    }
    let node = match call.arguments().get(position).map(|a| peel(a)) {
        Some(Expr::Arrow(arrow)) => Node::new(model.functions[id].node.file, arrow.span),
        Some(Expr::Fn(f)) => Node::new(model.functions[id].node.file, f.function.span),
        _ => return false,
    };
    let Some(function) = model.function_at(node) else { return false };
    let info = &model.functions[function];
    let suspends = info.is_async || info.is_generator;
    let why = if suspends { Why::Suspends } else { Why::ClosureArgument };
    inlining.insert(node, Decision { function, inline: !suspends, why });
    !suspends
}
