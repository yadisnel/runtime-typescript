//! The calls that the analysis marks, inlined where they are (`contracts/inlining.md`). It runs on the lowered
//! program, before the `async` functions are split and the preemption points are added.
//!
//! A function gets the code of the ones it calls after they got theirs, so a function that calls itself through
//! others keeps one of the calls. A closure that a function of the library calls is inlined once that function is.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_analysis::inline::{MAX_SMALL_SIZE, Why};
use rtc_analysis::model::Node;
use rtc_analysis::parallel::{Here, Workers, in_parallel};
use rtc_ir::{Function, Op, Program, Span, Value, import};

use crate::context::FunctionCx;
use crate::known_shapes;

mod environments;
mod frame;
mod splice;

pub(crate) use import::shape as share_shape;

pub(crate) use splice::{tidy, values_of};

use splice::Splice;

/// What the name of a function that calls a closure through another signature has.
const ADAPTER: &str = "#@adapter.";

/// How many instructions of the IR a small function may have, once it has the code of those it calls, for its own code to
/// go where it is called.
const MAX_WITH_CALLS: usize = 500;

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

/// The place of a function: its module and its position there.
type Place = (usize, usize);

/// Inlines in `program` the calls of `marks`, and removes the functions that nothing names afterwards.
pub fn run(program: &mut Program, marks: &Marks) {
    run_with(program, marks, &Here);
}

/// The same with `workers`, which find the functions that stay as they are.
pub fn run_with(program: &mut Program, marks: &Marks, workers: &dyn Workers) {
    if marks.is_empty() {
        for module in &mut program.modules {
            for at in 0..module.functions.len() {
                let answers = known_shapes::answered(module, &module.functions[at]);
                known_shapes::answer(&mut module.functions[at], &answers);
            }
        }
        return;
    }
    let functions = program.modules.iter().enumerate().flat_map(|(module, data)| {
        data.functions.iter().enumerate().map(move |(at, function)| (function.name.clone(), (module, at)))
    });
    let places: HashMap<String, Place> = functions.collect();
    let mut pass = Pass { program, marks, places, done: HashSet::new() };
    let order = pass.order();
    let changes = in_parallel(workers, order.len(), |at| pass.may_change(order[at]));
    for (place, may_change) in order.into_iter().zip(changes) {
        if may_change {
            pass.function(place);
        }
        pass.done.insert(place);
    }
    remove_unused(program, marks);
}

struct Pass<'p> {
    program: &'p mut Program,
    marks: &'p Marks,
    places: HashMap<String, Place>,
    /// The functions that have the code of those they call.
    done: HashSet<Place>,
}

impl Pass<'_> {
    /// The functions, each after those whose code it may take.
    fn order(&self) -> Vec<Place> {
        let all = self
            .program
            .modules
            .iter()
            .enumerate()
            .flat_map(|(module, data)| (0..data.functions.len()).map(move |at| (module, at)));
        let (mut order, mut seen) = (Vec::new(), HashSet::new());
        for start in all {
            if !seen.insert(start) {
                continue;
            }
            let mut stack = vec![(start, self.named(start))];
            while let Some((place, pending)) = stack.last_mut() {
                match pending.pop() {
                    Some(next) if seen.insert(next) => stack.push((next, self.named(next))),
                    Some(_) => {}
                    None => {
                        order.push(*place);
                        stack.pop();
                    }
                }
            }
        }
        order
    }

    /// The functions that the one at `place` may take the code of.
    fn named(&self, (module, at): Place) -> Vec<Place> {
        let data = &self.program.modules[module];
        let insts = data.functions[at].blocks.iter().flat_map(|block| &block.insts);
        let names = insts.filter_map(|inst| match &inst.op {
            Op::Call { function, .. } if self.mark(&data.name, inst.span, function).is_some() => Some(function),
            Op::MakeClosure { function, .. } if self.marks.is_closure(function) => Some(function),
            _ => None,
        });
        names.filter_map(|name| self.places.get(name).copied()).collect()
    }

    /// Why the analysis inlines the call of `function` at `span` of `module`, when it does.
    fn mark(&self, module: &str, span: Span, function: &str) -> Option<Why> {
        let calls = (span.call == 0).then_some(&self.marks.calls)?;
        calls.get(&(module.to_owned(), span, function.to_owned())).copied()
    }

    /// Whether the code of the function at `place` goes where it is called: the sizes do not count the code that
    /// a small function, or a closure with several calls, takes of others, which grows at each level.
    fn fits(&self, (module, at): Place, why: Why) -> bool {
        why != Why::Small || insts(&self.program.modules[module].functions[at]).nth(MAX_WITH_CALLS).is_none()
    }

    /// Whether the function at `place` may take the code of another one, or has a question that its code answers.
    fn may_change(&self, (module, at): Place) -> bool {
        let data = &self.program.modules[module];
        let may_take = insts(&data.functions[at]).any(|inst| match &inst.op {
            Op::Call { function, .. } => self.mark(&data.name, inst.span, function).is_some(),
            Op::CallIndirect { .. } => true,
            _ => false,
        });
        may_take || !known_shapes::answered(data, &data.functions[at]).is_empty()
    }

    fn function(&mut self, (module, at): Place) {
        let mut caller = self.program.modules[module].functions[at].clone();
        let mut taken = self.marked_calls(module, &mut caller);
        // An object whose shape the code knows may go, and then the code knows what its fields hold.
        loop {
            let answers = known_shapes::answered(&self.program.modules[module], &caller);
            let is_answered = known_shapes::answer(&mut caller, &answers);
            if !self.closures(module, &mut caller) && !is_answered {
                break;
            }
            taken = true;
        }
        if taken {
            tidy(&mut caller);
            frame::settle(&self.program.modules[module], &mut caller);
            self.program.modules[module].functions[at] = caller;
        }
    }

    /// Inlines the marked calls of `caller`; whether there was one.
    fn marked_calls(&mut self, module: usize, caller: &mut Function) -> bool {
        let name = self.program.modules[module].name.clone();
        let mut splice = Splice::new(caller);
        let mut pending: Vec<(usize, usize)> = (0..splice.function.blocks.len()).map(|block| (block, 0)).collect();
        while let Some((block, from)) = pending.pop() {
            let insts = &splice.function.blocks[block].insts;
            let found = insts.iter().enumerate().skip(from).find_map(|(position, inst)| match &inst.op {
                Op::Call { function, args } => {
                    let why = self.mark(&name, inst.span, function)?;
                    let place = self.callee(function, &splice.function.name).filter(|place| self.fits(*place, why))?;
                    Some((position, place, args.clone()))
                }
                _ => None,
            });
            if let Some((position, place, args)) = found {
                let code = self.imported(place, module);
                pending.extend(splice.call((block, position), code, &args, &self.program.modules[module]));
            }
        }
        splice.finish()
    }

    /// Inlines the first call of a closure that `caller` makes itself, after giving the reads of the environments it
    /// makes what they hold; whether it changed something.
    fn closures(&mut self, module: usize, caller: &mut Function) -> bool {
        environments::forward(caller, self.marks.keeps_named);
        let made: HashMap<Value, (&String, Option<Value>)> = insts(caller)
            .filter_map(|inst| match &inst.op {
                Op::MakeClosure { function, env } => Some((inst.result?, (function, *env))),
                _ => None,
            })
            .collect();
        let casts: HashMap<Value, Value> =
            insts(caller).filter_map(|inst| Some((inst.result?, environments::cast_of_closure(inst)?))).collect();
        let calls = caller.blocks.iter().enumerate().flat_map(|(block, data)| {
            data.insts.iter().enumerate().map(move |(position, inst)| (block, position, inst))
        });
        let written = |closure: &Value| std::iter::successors(Some(*closure), |value| casts.get(value).copied()).last();
        let mut times: HashMap<Value, usize> = HashMap::new();
        for inst in insts(caller) {
            if let Op::CallIndirect { closure, .. } = &inst.op {
                *times.entry(written(closure).unwrap_or(*closure)).or_default() += 1;
            }
        }
        let found = calls.into_iter().find_map(|(block, position, inst)| {
            let Op::CallIndirect { closure, args } = &inst.op else { return None };
            let written = written(closure)?;
            let (function, env) = made.get(&written)?;
            let place = self.callee(function, &caller.name).filter(|_| self.marks.is_closure(function))?;
            // Each call of the closure takes a copy, and a closure written in this one is in each of them.
            let why = if times[&written] == 1 { Why::CalledOnce } else { Why::Small };
            if !self.fits(place, why) {
                return None;
            }
            // Without an environment nothing reads the parameter.
            let args = [env.unwrap_or(*closure)].into_iter().chain(args.iter().copied()).collect::<Vec<_>>();
            let reads = env.is_some() || !self.reads_environment(place);
            reads.then_some(((block, position), place, args))
        });
        let Some((at, place, args)) = found else { return false };
        let has_env =
            !matches!(&caller.blocks[at.0].insts[at.1].op, Op::CallIndirect { closure, .. } if *closure == args[0]);
        let mut code = self.imported(place, module);
        if !has_env {
            let env = code.params[0].value;
            code.locals.retain(|local| local.value != env);
        }
        let mut splice = Splice::new(caller);
        splice.call(at, code, &args, &self.program.modules[module]);
        splice.finish()
    }

    /// Whether the function of a closure reads its environment.
    fn reads_environment(&self, (module, at): Place) -> bool {
        let function = &self.program.modules[module].functions[at];
        insts(function).any(|inst| inst.uses().contains(&function.params[0].value))
    }

    /// The place of `function`, when `caller` can take its code: it is another function, which does not wait and has the
    /// code of those it calls.
    fn callee(&self, function: &str, caller: &str) -> Option<Place> {
        let place = *self.places.get(function)?;
        let data = &self.program.modules[place.0].functions[place.1];
        (function != caller && self.done.contains(&place) && data.suspends.is_none()).then_some(place)
    }

    /// The function at `place` as one of `module`.
    fn imported(&mut self, place: Place, module: usize) -> Function {
        let function = self.program.modules[place.0].functions[place.1].clone();
        if place.0 == module {
            return function;
        }
        let mut target = std::mem::take(&mut self.program.modules[module]);
        let function = import::function(&self.program.modules[place.0], &mut target, function);
        self.program.modules[module] = target;
        function
    }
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
