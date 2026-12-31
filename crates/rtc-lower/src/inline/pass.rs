//! The walk that inlines the calls of a program, with several functions at a time.
//!
//! The functions have an order, each after those whose code it may take. A function takes the code only of functions that
//! go before it, and waits for them. What it brings from another module gives its own module new shapes, unions and
//! declarations, whose numbers depend on who comes first, so it also waits there for the functions of its module that go
//! before it and may bring something. With that, the IR is the one that a walk in the order gives.

use std::collections::{HashMap, HashSet};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use rtc_analysis::inline::Why;
use rtc_analysis::parallel::{Before, Workers, in_parallel, in_turns};
use rtc_ir::{Function, Module, Op, Program, Span, Value, import};

use super::splice::{Splice, tidy};
use super::{Marks, environments, frame, insts};
use crate::known_shapes;

/// How many instructions of the IR a small function may have, once it has the code of those it calls, for its own code to
/// go where it is called.
const MAX_WITH_CALLS: usize = 500;

/// The place of a function: its module and its position there.
type Place = (usize, usize);

/// Answers the questions about shapes of a program where nothing is inlined.
pub(super) fn answer_alone(program: &mut Program, workers: &dyn Workers) {
    let places = places(&program.modules);
    let changed = in_parallel(workers, places.len(), |at| {
        let (module, position) = places[at];
        let data = &program.modules[module];
        let answers = known_shapes::answered(data, &data.functions[position]);
        (!answers.is_empty()).then(|| {
            let mut function = data.functions[position].clone();
            known_shapes::answer(&mut function, &answers);
            function
        })
    });
    for ((module, position), function) in places.into_iter().zip(changed) {
        if let Some(function) = function {
            program.modules[module].functions[position] = function;
        }
    }
}

/// Inlines the calls of `marks`.
pub(super) fn run(program: &mut Program, marks: &Marks, workers: &dyn Workers) {
    let modules = std::mem::take(&mut program.modules);
    let all = places(&modules);
    let name = |(module, at): Place| modules[module].functions[at].name.clone();
    let by_name: HashMap<String, Place> = all.iter().map(|place| (name(*place), *place)).collect();
    let looks = in_parallel(workers, all.len(), |at| look(&modules, marks, &by_name, all[at]));
    let changing: HashSet<Place> = all.iter().zip(&looks).filter(|(_, look)| look.takes).map(|(at, _)| *at).collect();
    let named: HashMap<Place, Vec<Place>> = all.iter().copied().zip(looks.into_iter().map(|look| look.named)).collect();
    let order = order(&all, &named);
    let mut takers = vec![Vec::new(); modules.len()];
    for (turn, place) in order.iter().enumerate().filter(|(_, place)| changing.contains(place)) {
        takers[place.0].push(turn);
    }
    let turns: HashMap<Place, usize> = order.iter().enumerate().map(|(turn, place)| (*place, turn)).collect();
    let levels = levels(&order, &named, &turns);
    let pass = Pass { marks, modules: modules.into_iter().map(RwLock::new).collect(), order, by_name, turns, takers };
    let done = in_turns(workers, &levels, |before| {
        Turn { pass: &pass, before, module: pass.order[before.turn()].0 }.function()
    });
    let modules = pass.modules.into_iter().map(|module| module.into_inner().unwrap_or_else(PoisonError::into_inner));
    program.modules = modules.collect();
    for ((module, at), done) in pass.order.into_iter().zip(done) {
        if let Some(function) = done {
            program.modules[module].functions[at] = function;
        }
    }
}

/// The places of the functions of `modules`.
fn places(modules: &[Module]) -> Vec<Place> {
    let all = modules.iter().enumerate();
    all.flat_map(|(module, data)| (0..data.functions.len()).map(move |at| (module, at))).collect()
}

/// What the code of a function says before anything is inlined.
struct Look {
    /// The functions whose code it may take.
    named: Vec<Place>,
    /// Whether it has a call that may be inlined.
    takes: bool,
}

fn look(modules: &[Module], marks: &Marks, by_name: &HashMap<String, Place>, (module, at): Place) -> Look {
    let data = &modules[module];
    let mut look = Look { named: Vec::new(), takes: false };
    for inst in insts(&data.functions[at]) {
        let name = match &inst.op {
            Op::Call { function, .. } if mark(marks, &data.name, inst.span, function).is_some() => {
                look.takes = true;
                function
            }
            Op::MakeClosure { function, .. } if marks.is_closure(function) => function,
            Op::CallIndirect { .. } => {
                look.takes = true;
                continue;
            }
            _ => continue,
        };
        look.named.extend(by_name.get(name).copied());
    }
    look
}

/// Why the analysis inlines the call of `function` at `span` of `module`, when it does.
fn mark(marks: &Marks, module: &str, span: Span, function: &str) -> Option<Why> {
    let calls = (span.call == 0).then_some(&marks.calls)?;
    calls.get(&(module.to_owned(), span, function.to_owned())).copied()
}

/// The functions of `all`, each after those it has in `named`.
fn order(all: &[Place], named: &HashMap<Place, Vec<Place>>) -> Vec<Place> {
    let (mut order, mut seen) = (Vec::new(), HashSet::new());
    let named = |place: Place| named.get(&place).cloned().unwrap_or_default();
    for start in all {
        if !seen.insert(*start) {
            continue;
        }
        let mut stack = vec![(*start, named(*start))];
        while let Some((place, pending)) = stack.last_mut() {
            match pending.pop() {
                Some(next) if seen.insert(next) => {
                    let of_next = named(next);
                    stack.push((next, of_next));
                }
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

/// The level of each function of `order`: over those of the functions before it that it has in `named`.
fn levels(order: &[Place], named: &HashMap<Place, Vec<Place>>, turns: &HashMap<Place, usize>) -> Vec<usize> {
    let mut levels: Vec<usize> = Vec::with_capacity(order.len());
    for (turn, place) in order.iter().enumerate() {
        let before = named[place].iter().map(|other| turns[other]).filter(|other| *other < turn);
        levels.push(before.map(|other| levels[other] + 1).max().unwrap_or_default());
    }
    levels
}

/// The state that the functions share while the calls are inlined.
struct Pass<'p> {
    marks: &'p Marks,
    /// The modules. Their functions stay as they were until the end.
    modules: Vec<RwLock<Module>>,
    order: Vec<Place>,
    by_name: HashMap<String, Place>,
    /// The turn of each function, its position in the order.
    turns: HashMap<Place, usize>,
    /// The turns of the functions of each module that may take the code of another one, in order.
    takers: Vec<Vec<usize>>,
}

/// What a turn leaves: its function with the code of those it calls, or nothing when it stays as it was.
type Done = Option<Function>;

impl Pass<'_> {
    fn read(&self, module: usize) -> RwLockReadGuard<'_, Module> {
        self.modules[module].read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, module: usize) -> RwLockWriteGuard<'_, Module> {
        self.modules[module].write().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The turn of a function.
struct Turn<'t> {
    pass: &'t Pass<'t>,
    before: &'t Before<'t, Done>,
    /// The module of the function.
    module: usize,
}

impl Turn<'_> {
    /// What `ask` says of the function at `place`, whose turn went before, as that turn left it. No module is locked by
    /// who calls it, since it waits.
    fn of<R>(&self, place: Place, ask: impl FnOnce(&Function) -> R) -> R {
        match self.before.of(self.pass.turns[&place]) {
            Some(function) => ask(function),
            None => ask(&self.pass.read(place.0).functions[place.1]),
        }
    }

    /// The function of the turn with the code of those it calls, unless it stays as it was.
    fn function(&self) -> Done {
        let (pass, module) = (self.pass, self.module);
        let at = pass.order[self.before.turn()].1;
        let mut answers = None;
        if pass.takers[module].binary_search(&self.before.turn()).is_err() {
            let data = pass.read(module);
            answers = Some(known_shapes::answered(&data, &data.functions[at])).filter(|answers| !answers.is_empty());
            answers.as_ref()?;
        }
        let mut caller = pass.read(module).functions[at].clone();
        let mut taken = self.marked_calls(&mut caller);
        // An object whose shape the code knows may go, and then the code knows what its fields hold.
        loop {
            let answers = answers.take().unwrap_or_else(|| known_shapes::answered(&pass.read(module), &caller));
            let is_answered = known_shapes::answer(&mut caller, &answers);
            if !self.closures(&mut caller) && !is_answered {
                break;
            }
            taken = true;
        }
        taken.then(|| {
            tidy(&mut caller);
            frame::settle(&pass.read(module), &mut caller);
            caller
        })
    }

    /// Whether the code of the function at `place` goes where it is called: the sizes do not count the code that
    /// a small function, or a closure with several calls, takes of others, which grows at each level.
    fn fits(&self, place: Place, why: Why) -> bool {
        why != Why::Small || self.of(place, |function| insts(function).nth(MAX_WITH_CALLS).is_none())
    }

    /// Inlines the marked calls of `caller`; whether there was one.
    fn marked_calls(&self, caller: &mut Function) -> bool {
        let name = self.pass.read(self.module).name.clone();
        let mut splice = Splice::new(caller);
        let mut pending: Vec<(usize, usize)> = (0..splice.function.blocks.len()).map(|block| (block, 0)).collect();
        while let Some((block, from)) = pending.pop() {
            let insts = &splice.function.blocks[block].insts;
            let found = insts.iter().enumerate().skip(from).find_map(|(position, inst)| match &inst.op {
                Op::Call { function, args } => {
                    let why = mark(self.pass.marks, &name, inst.span, function)?;
                    let place = self.callee(function).filter(|place| self.fits(*place, why))?;
                    Some((position, place, args.clone()))
                }
                _ => None,
            });
            if let Some((position, place, args)) = found {
                let code = self.imported(place);
                pending.extend(splice.call((block, position), code, &args, &self.pass.read(self.module)));
            }
        }
        splice.finish()
    }

    /// Inlines the first call of a closure that `caller` makes itself, after giving the reads of
    /// the environments it makes what they hold; whether it changed something.
    fn closures(&self, caller: &mut Function) -> bool {
        environments::forward(caller, self.pass.marks.keeps_named);
        let Some((at, place, args)) = self.closure_call(caller) else { return false };
        let has_env =
            !matches!(&caller.blocks[at.0].insts[at.1].op, Op::CallIndirect { closure, .. } if *closure == args[0]);
        let mut code = self.imported(place);
        if !has_env {
            let env = code.params[0].value;
            code.locals.retain(|local| local.value != env);
        }
        let mut splice = Splice::new(caller);
        splice.call(at, code, &args, &self.pass.read(self.module));
        splice.finish()
    }

    /// The first call of a closure that `caller` makes itself whose code goes there: its block and its position, the place
    /// of the function and its arguments.
    fn closure_call(&self, caller: &Function) -> Option<((usize, usize), Place, Vec<Value>)> {
        let made: HashMap<Value, (&String, Option<Value>)> = insts(caller)
            .filter_map(|inst| match &inst.op {
                Op::MakeClosure { function, env } => Some((inst.result?, (function, *env))),
                _ => None,
            })
            .collect();
        let casts: HashMap<Value, Value> =
            insts(caller).filter_map(|inst| Some((inst.result?, environments::cast_of_closure(inst)?))).collect();
        let mut calls = caller.blocks.iter().enumerate().flat_map(|(block, data)| {
            data.insts.iter().enumerate().map(move |(position, inst)| (block, position, inst))
        });
        let written = |closure: &Value| std::iter::successors(Some(*closure), |value| casts.get(value).copied()).last();
        let mut times: HashMap<Value, usize> = HashMap::new();
        for inst in insts(caller) {
            if let Op::CallIndirect { closure, .. } = &inst.op {
                *times.entry(written(closure).unwrap_or(*closure)).or_default() += 1;
            }
        }
        calls.find_map(|(block, position, inst)| {
            let Op::CallIndirect { closure, args } = &inst.op else { return None };
            let written = written(closure)?;
            let (function, env) = made.get(&written)?;
            let place = self.callee(function).filter(|_| self.pass.marks.is_closure(function))?;
            // Each call of the closure takes a copy, and a closure written in this one is in each of them.
            let why = if times[&written] == 1 { Why::CalledOnce } else { Why::Small };
            if !self.fits(place, why) {
                return None;
            }
            // Without an environment nothing reads the parameter.
            let args = [env.unwrap_or(*closure)].into_iter().chain(args.iter().copied()).collect::<Vec<_>>();
            let reads = env.is_some() || !self.of(place, reads_environment);
            reads.then_some(((block, position), place, args))
        })
    }

    /// The place of `function`, when that of the turn can take its code: it goes before, so it has the code of those it
    /// calls, and it does not wait.
    fn callee(&self, function: &str) -> Option<Place> {
        let place = *self.pass.by_name.get(function)?;
        let goes_before = self.pass.turns[&place] < self.before.turn();
        (goes_before && self.of(place, |function| function.suspends.is_none())).then_some(place)
    }

    /// The function at `place`, whose turn went before, as one of the module of the turn.
    fn imported(&self, place: Place) -> Function {
        let (pass, module, turn) = (self.pass, self.module, self.before.turn());
        let function = self.of(place, Function::clone);
        if place.0 == module {
            return function;
        }
        for before in pass.takers[module].iter().take_while(|before| **before < turn) {
            let _ = self.before.of(*before);
        }
        // Every function locks its two modules in the same order, so no two of them wait for each other.
        if place.0 < module {
            let from = pass.read(place.0);
            import::function(&from, &mut pass.write(module), function)
        } else {
            let mut to = pass.write(module);
            import::function(&pass.read(place.0), &mut to, function)
        }
    }
}

/// Whether the function of a closure reads its environment.
fn reads_environment(function: &Function) -> bool {
    insts(function).any(|inst| inst.uses().contains(&function.params[0].value))
}
