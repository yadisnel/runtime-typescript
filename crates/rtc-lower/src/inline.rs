//! The calls that the analysis marks, inlined where they are (`contracts/inlining.md`). It runs on the lowered
//! program, before the `async` functions are split and the preemption points are added.
//!
//! A function gets the code of the ones it calls after they got theirs, so a function that calls itself through
//! others keeps one of the calls. A closure that a function of the library calls is inlined once that function is.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_analysis::inline::{MAX_SMALL_SIZE, Why};
use rtc_analysis::model::Node;
use rtc_analysis::parallel::{Here, Workers};
use rtc_ir::{Function, Op, Program, Span, import};

use crate::context::FunctionCx;

mod environments;
mod frame;
mod pass;
mod splice;

pub(crate) use import::shape as share_shape;

pub(crate) use splice::{tidy, values_of};

/// What the name of a function that calls a closure through another signature has.
const ADAPTER: &str = "#@adapter.";

/// What the analysis says that is inlined, by the names of the functions of the IR.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// The calls, by the name of the module, the place and the function called, and why each one is inlined.
    calls: BTreeMap<(String, Span, String), Why>,
    /// The calls through a value that the analysis inlines once the function that it holds has a name.
    of_values: BTreeSet<(String, Span)>,
    /// The functions nothing else calls.
    once: BTreeSet<String>,
    /// The functions of the closures.
    closures: BTreeSet<String>,
    /// Whether the objects that a variable of the program names stay, as a development build wants.
    keeps_named: bool,
}

impl Marks {
    /// Adds what is inlined in another module.
    pub(crate) fn join(&mut self, next: Self) {
        self.calls.extend(next.calls);
        self.of_values.extend(next.of_values);
        self.once.extend(next.once);
        self.closures.extend(next.closures);
        self.keeps_named |= next.keeps_named;
    }

    /// No marks yet, for a release build or for one of development.
    pub(crate) fn of_build(release: bool) -> Self {
        Self { keeps_named: !release, ..Self::default() }
    }

    /// Whether nothing is inlined.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.calls.is_empty() && self.closures.is_empty()
    }

    /// Notes that the call through a value at `span` of `module` calls `function` by its name now.
    pub(crate) fn name_call(&mut self, module: &str, span: Span, function: &str) {
        if self.of_values.contains(&(module.to_owned(), span)) {
            self.calls.insert((module.to_owned(), span, function.to_owned()), Why::Small);
        }
    }

    /// Whether the code of `function`, that of a closure, runs where the closure is called.
    fn is_closure(&self, function: &str) -> bool {
        self.closures.contains(function) || function.contains(ADAPTER)
    }
}

impl FunctionCx<'_, '_> {
    /// Notes that the call of `function` being lowered is inlined, when the analysis says so.
    pub fn mark_call(&self, function: &str) {
        let node = Node::new(self.cx.file, self.source);
        let Some(decision) = self.cx.shared.analysis.inlining.get(&node).filter(|decision| decision.inline) else {
            return;
        };
        let mut marks = self.cx.shared.marks.borrow_mut();
        marks.calls.insert((self.cx.out.name.clone(), self.body.span, function.to_owned()), decision.why);
        if decision.why == Why::CalledOnce {
            marks.once.insert(function.to_owned());
        }
    }

    /// Notes that the call through a value being lowered is inlined if the function gets a name, when the analysis says
    /// so. Its binding still holds the function, so a long one that nothing else calls would have its code twice.
    pub fn mark_call_of_value(&self) {
        let node = Node::new(self.cx.file, self.source);
        let shared = self.cx.shared;
        let decision = shared.analysis.inlining.get(&node).filter(|decision| decision.inline);
        if decision.is_some_and(|decision| shared.model.functions[decision.function].size < MAX_SMALL_SIZE) {
            shared.marks.borrow_mut().of_values.insert((self.cx.out.name.clone(), self.body.span));
        }
    }

    /// Notes that the call of `function` made next is the only one it has, so its code goes there whatever its size.
    pub fn mark_only_call(&self, function: &str) {
        let mut marks = self.cx.shared.marks.borrow_mut();
        marks.calls.insert((self.cx.out.name.clone(), self.body.span, function.to_owned()), Why::CalledOnce);
        marks.once.insert(function.to_owned());
    }

    /// Notes that `function` goes when no call is left of it.
    pub fn may_go(&self, function: &str) {
        self.cx.shared.marks.borrow_mut().once.insert(function.to_owned());
    }

    /// Notes that the code of the closure written at `span`, `function`, runs where it is called, when the analysis says so.
    pub fn mark_closure(&self, span: rtc_swc::common::Span, function: &str) {
        let node = Node::new(self.cx.file, span);
        if self.cx.shared.analysis.inlining.get(&node).is_some_and(|decision| decision.inline) {
            self.cx.shared.marks.borrow_mut().closures.insert(function.to_owned());
        }
    }
}

/// Inlines in `program` the calls of `marks`, and removes the functions that nothing names afterwards.
pub fn run(program: &mut Program, marks: &Marks) {
    run_with(program, marks, &Here);
}

/// The same with `workers`. The IR does not depend on them.
pub fn run_with(program: &mut Program, marks: &Marks, workers: &dyn Workers) {
    if marks.is_empty() {
        pass::answer_alone(program, workers);
        return;
    }
    pass::run(program, marks, workers);
    remove_unused(program, marks);
}

/// The instructions of `function`.
fn insts(function: &Function) -> impl Iterator<Item = &rtc_ir::Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

/// The functions that `module` names in its vtables or in the code of `function`.
fn names(function: &Function) -> impl Iterator<Item = &str> {
    insts(function).filter_map(|inst| match &inst.op {
        Op::Call { function, .. } | Op::MakeClosure { function, .. } => Some(&**function),
        Op::PromiseWait { resume, .. } => Some(&**resume),
        _ => None,
    })
}

/// Removes the functions that only an inlined call or an inlined closure named.
fn remove_unused(program: &mut Program, marks: &Marks) {
    let can_go = |name: &str| marks.once.contains(name) || marks.is_closure(name);
    let functions = program.modules.iter().flat_map(|module| &module.functions);
    let by_name: HashMap<&str, &Function> = functions.map(|function| (&*function.name, function)).collect();
    let slots = program.modules.iter().flat_map(|module| &module.vtables).flat_map(|vtable| &vtable.slots);
    let named = slots.filter_map(|slot| slot.function.as_deref());
    let mut pending: Vec<&str> = by_name.keys().copied().filter(|name| !can_go(name)).chain(named).collect();
    let mut kept: HashSet<&str> = HashSet::new();
    while let Some(name) = pending.pop() {
        if kept.insert(name) {
            pending.extend(by_name.get(name).into_iter().flat_map(|function| names(function)));
        }
    }
    let gone: HashSet<String> =
        by_name.keys().filter(|name| !kept.contains(**name)).map(|name| (*name).to_owned()).collect();
    for module in &mut program.modules {
        module.functions.retain(|function| !gone.contains(&function.name));
        module.declarations.retain(|declaration| !gone.contains(&declaration.name));
    }
}
