//! Inlining decisions (`contracts/inlining.md`), taken on the direct calls of [`crate::devirt`]: small
//! functions within a growth limit, functions called once, and the closures written as the argument of a function of
//! the library that calls them for each element.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{Expr, Prop, PropOrSpread};
use rtc_swc::common::Span;

use crate::devirt::{Target, Targets};
use crate::graph::{recursive, targets_first};
use crate::model::{FunctionId, FunctionInfo, FunctionKind, Model, Node, callee_member, member_name, peel};
use crate::natives;
use crate::reach::{IMPLICIT_MEMBERS, Reach, is_of_protocol};
use crate::uses::{CallSite, MemberUseKind, NameUse};
use crate::validated::told_names;

/// The size under which a function is small.
pub const MAX_SMALL_SIZE: u32 = 40;
/// The size up to which the code of a function, with what it took in, is as short as the call that it takes the place of.
pub const MAX_FREE_SIZE: u32 = 4;
/// How many times its original size a function may take in small functions, each with the code that it took in itself.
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
    /// It makes an error of the library: a path that is seldom taken, whose code no caller needs to have.
    MakesError,
    /// It is not small, and other calls use it.
    Large,
    /// Its caller has taken in all it may.
    Growth,
}

/// The decision taken for a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    /// The function called; the first one, when the class of the receiver tells which.
    pub function: FunctionId,
    /// Whether it is inlined.
    pub inline: bool,
    /// Why.
    pub why: Why,
}

/// The decisions, by the node of the call; for a closure argument, by the node of the closure.
pub type Inlining = BTreeMap<Node, Decision>;

/// The calls between the functions of a program.
struct Calls {
    /// The functions that each one calls, and those written in it: as far as recursion goes, they run when it does.
    edges: Vec<Vec<FunctionId>>,
    /// How many calls each function has.
    counts: Vec<usize>,
}

impl Calls {
    fn new(model: &Model<'_>, reach: &Reach, targets: &Targets) -> Self {
        let count = model.functions.len();
        let mut calls = Self { edges: vec![Vec::new(); count], counts: vec![0; count] };
        for id in &reach.functions {
            let uses = &model.uses[*id];
            for call in &uses.calls {
                let called = targets.calls.get(&call.node).map(|d| d.target.functions()).unwrap_or_default();
                for function in &called {
                    calls.counts[*function] += 1;
                }
                calls.edges[*id].extend(called);
            }
            calls.edges[*id].extend(&uses.functions);
        }
        calls
    }
}

/// Decides the calls of the functions `reach` found. `exports` are functions other code calls too.
#[must_use]
pub fn decide(model: &Model<'_>, reach: &Reach, targets: &Targets, exports: &BTreeSet<FunctionId>) -> Inlining {
    let calls = Calls::new(model, reach, targets);
    let recursive = recursive(&calls.edges);
    let elsewhere = used_otherwise(model, reach);
    let is_once = |function: &FunctionId| {
        calls.counts[*function] == 1 && !elsewhere.contains(function) && !exports.contains(function)
    };
    let mut inlining = Inlining::new();
    // The size of each function with the code that it takes in. A copy of a function has that code too, so the functions
    // that a function calls are decided before it.
    let mut whole: Vec<u32> = model.functions.iter().map(|info| info.size).collect();
    for id in targets_first(&calls.edges).into_iter().filter(|id| reach.functions.contains(id)) {
        let uses = &model.uses[id];
        let mut budget = model.functions[id].size.saturating_mul(MAX_GROWTH);
        for call in &uses.calls {
            let takes_closure = closure_argument(model, id, call, targets, &mut inlining);
            let functions = known_functions(targets, call);
            let Some(first) = functions.first() else { continue };
            let infos = || functions.iter().map(|function| &model.functions[*function]);
            let size = functions.iter().fold(0, |sum: u32, function| sum.saturating_add(whole[*function]));
            let (inline, why) = if infos().any(|info| info.is_async || info.is_generator) {
                (false, Why::Suspends)
            } else if functions.iter().any(|function| recursive[*function]) {
                (false, Why::Recursive)
            } else if infos().any(|info| makes_error(model, info)) {
                (false, Why::MakesError)
            } else if functions.iter().all(is_once) {
                (true, Why::CalledOnce)
            } else if takes_closure {
                (true, Why::ClosureArgument)
            } else if infos().any(|info| info.size >= MAX_SMALL_SIZE) {
                (false, Why::Large)
            } else if size <= MAX_FREE_SIZE {
                (true, Why::Small)
            } else if size > budget {
                (false, Why::Growth)
            } else {
                budget -= size;
                (true, Why::Small)
            };
            inlining.insert(call.node, Decision { function: *first, inline, why });
            if inline {
                whole[id] = whole[id].saturating_add(size);
                closures_of_arguments(model, id, call, &mut inlining);
            }
        }
        let is_taken = |f: &&FunctionId| inlining.get(&model.functions[**f].node).is_some_and(|d| d.inline);
        let closures = uses.functions.iter().filter(is_taken).fold(0, |sum: u32, f| sum.saturating_add(whole[*f]));
        whole[id] = whole[id].saturating_add(closures);
    }
    inlining
}

/// Whether `info` is the constructor of an error class of the library.
fn makes_error(model: &Model<'_>, info: &FunctionInfo<'_>) -> bool {
    info.kind == FunctionKind::Constructor && model.program.declares_errors(info.node.file)
}

/// The functions that `call` may run when the code of each one is known there.
fn known_functions(targets: &Targets, call: &CallSite<'_>) -> Vec<FunctionId> {
    match targets.calls.get(&call.node).map(|d| &d.target) {
        Some(Target::Direct(function)) => vec![*function],
        // The receiver is asked for its class, and each answer has a call of its own.
        Some(Target::ByClass(found)) => found.iter().map(|(_, function)| *function).collect(),
        _ => Vec::new(),
    }
}

/// The closures written in the arguments of an inlined call, by themselves or in an object literal: the code of the
/// function has them where they are made, so a call of one of them runs its code there.
fn closures_of_arguments(model: &Model<'_>, id: FunctionId, call: &CallSite<'_>, inlining: &mut Inlining) {
    for argument in call.arguments() {
        let written = match peel(argument) {
            Expr::Object(object) => object.props.iter().filter_map(value_of).collect(),
            other => vec![other],
        };
        for span in written.into_iter().filter_map(closure_span) {
            let node = Node::new(model.functions[id].node.file, span);
            let Some(function) = model.function_at(node) else { continue };
            let info = &model.functions[function];
            if !info.is_async && !info.is_generator {
                inlining.entry(node).or_insert(Decision { function, inline: true, why: Why::ClosureArgument });
            }
        }
    }
}

/// The value of the property `prop` of an object literal, written with its name.
fn value_of(prop: &PropOrSpread) -> Option<&Expr> {
    let PropOrSpread::Prop(prop) = prop else { return None };
    let Prop::KeyValue(pair) = &**prop else { return None };
    Some(peel(&pair.value))
}

/// The place of the closure that `expr` writes.
fn closure_span(expr: &Expr) -> Option<Span> {
    match expr {
        Expr::Arrow(arrow) => Some(arrow.span),
        Expr::Fn(f) => Some(f.function.span),
        _ => None,
    }
}

/// The functions something other than a call uses: a name or a member read, a JSX element, the language itself.
fn used_otherwise(model: &Model<'_>, reach: &Reach) -> BTreeSet<FunctionId> {
    let bindings = model.binding_uses.iter().filter(|(symbol, _)| reach.bindings.contains(symbol)).map(|(_, u)| u);
    let values = reach.functions.iter().map(|id| &model.uses[*id]).chain(bindings);
    let mut used: BTreeSet<FunctionId> = BTreeSet::new();
    let mut read: BTreeSet<&str> = BTreeSet::from(IMPLICIT_MEMBERS);
    let mut told: BTreeSet<&str> = BTreeSet::new();
    for uses in values {
        let named = uses.names.iter().filter(|(_, how)| *how == NameUse::Value).map(|(symbol, _)| symbol);
        let exported = uses.members.iter().filter(|m| m.kind != MemberUseKind::Called);
        let symbols = named.chain(&uses.components).chain(exported.clone().filter_map(|m| m.export.as_ref()));
        used.extend(symbols.filter_map(|symbol| model.function_of(*symbol)));
        read.extend(exported.map(|m| m.name.as_str()));
        told.extend(told_names(model, uses));
    }
    // A method read as a value, or that the language calls by itself, has callers that are not counted.
    let is_read = |f: &FunctionId| {
        let info = &model.functions[*f];
        let is_named = read.contains(&*info.name) || is_of_protocol(&info.name);
        let is_told = reach.reads_by_name || told.contains(&*info.name);
        info.class.is_some() && (is_named || (is_told && info.kind == FunctionKind::Getter))
    };
    used.extend(reach.functions.iter().filter(|f| is_read(f)));
    used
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
    let written = call.arguments().get(position).and_then(|argument| closure_span(peel(argument)));
    let Some(span) = written else { return false };
    let node = Node::new(model.functions[id].node.file, span);
    let Some(function) = model.function_at(node) else { return false };
    let info = &model.functions[function];
    let suspends = info.is_async || info.is_generator;
    let why = if suspends { Why::Suspends } else { Why::ClosureArgument };
    inlining.insert(node, Decision { function, inline: !suspends, why });
    !suspends
}
