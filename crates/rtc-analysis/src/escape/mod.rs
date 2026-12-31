//! Escape analysis (`contracts/escape-rules.md`): where each allocation of the program lives.
//! The first phase summarizes every function bottom up: how the values its callers see reach each other and what
//! must outlive a request. The second goes from the entry points down and gives each function the longest life any
//! caller asks of what it returns or stores, and whether it runs inside a request, outside, or both.

pub mod build;
pub mod facts;
mod generators;
pub mod graph;
mod lower;
mod lower_calls;
pub mod ops;
mod patterns;
mod settled;
pub mod summary;

use std::collections::{BTreeMap, BTreeSet};

use rtc_types::ir::SymbolId;

use crate::Options;
use crate::escape::build::{Built, build};
use crate::escape::facts::Facts;
use crate::escape::graph::{Label, Level, Place, Reason, Var, higher};
use crate::escape::ops::{AllocationKind, CalleeOp, Flow, Op, SiteOp};
use crate::escape::settled::{Life, Settled};
use crate::escape::summary::Summary;
use crate::model::{FunctionId, FunctionKind, Model, Node};
use crate::mono::THEN;
use crate::natives::Arguments;
use crate::parallel::{Workers, in_parallel};
use crate::reach::Reach;
use crate::served::{self, SERVE};

/// The size under which a function that runs inside and outside requests is compiled twice (cost rule of
/// `contracts/escape-rules.md`).
pub const MAX_SIZE_COMPILED_TWICE: u32 = 200;

/// Where an allocation lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Region {
    /// The frame of its function.
    Stack,
    /// The arena of the request or of the server task.
    Arena,
    /// The heap of the core.
    Heap,
    /// The arena inside a request and the heap outside: its function runs in both.
    Both,
}

/// How a function that runs inside and outside requests is compiled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Versions {
    /// Once: it runs in one of the two, or allocates nothing that depends on it.
    One,
    /// Twice, each version with its region.
    Two,
    /// Once, with a branch on the current arena at each allocation of [`Region::Both`].
    Branch,
}

/// The decision taken for an allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allocation {
    /// The function it is in.
    pub function: FunctionId,
    /// Where it lives.
    pub region: Region,
    /// Why.
    pub reason: Reason,
}

/// Where a function runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runs {
    /// Inside a request.
    pub inside: bool,
    /// Outside: in the initialization of a module, a timer, or a task that nothing waits for.
    pub outside: bool,
    /// How it is compiled.
    pub versions: Versions,
}

/// The result of the analysis.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Escape {
    /// Every allocation of the functions that run, by its node and what it makes.
    pub allocations: BTreeMap<(Node, AllocationKind), Allocation>,
    /// Where the cell of each captured variable goes, when it has one: a variable that is assigned has it, and one that
    /// a closure reads before its declaration runs.
    pub captured: BTreeMap<SymbolId, Region>,
    /// The functions that capture nothing but others of them and local classes, which live as long as the core. If the
    /// value of one has an environment, it goes in the heap, and so does the cell of a variable that is one of them.
    pub constant: BTreeSet<Node>,
    /// The functions whose rest parameter lives as long as the core. What calls one through a type with its rest
    /// parameter elsewhere makes the array without knowing which function it is for, so the function takes it to the heap.
    pub kept_rests: BTreeSet<Node>,
    /// Where each function runs.
    pub functions: BTreeMap<FunctionId, Runs>,
    /// The variables of the modules that nothing reads: an assignment to one stores nothing.
    pub unread: BTreeSet<SymbolId>,
}

/// What the callers ask of a function.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Context {
    levels: BTreeMap<Place, Life>,
    inside: bool,
    outside: bool,
}

/// Analyses the functions `reach` found. `handlers` are the exports the server calls with a request, each a file and
/// a name; `options` what else the build knows; `workers` reads the functions.
#[must_use]
pub fn analyze(
    model: &Model<'_>,
    reach: &Reach,
    handlers: &[(usize, String)],
    options: &Options,
    workers: &dyn Workers,
) -> Escape {
    let facts = Facts::new(model, reach, options);
    let flows = in_parallel(workers, model.functions.len(), |id| {
        if reach.functions.contains(&id) { lower::lower(model, &facts, id) } else { Flow::default() }
    });
    let built = summarize(model, reach, &flows);
    let settled = in_parallel(workers, built.len(), |id| Settled::new(&built[id].graph));
    let known = Known { model, built: &built, settled: &settled, flows: &flows };
    let mut down = Down {
        known,
        contexts: BTreeMap::new(),
        demands: Demands::default(),
        callers: BTreeMap::new(),
        makers: known.makers(),
        pending: BTreeSet::new(),
    };
    down.start(reach, handlers, &facts);
    down.run();
    // A function nothing here calls is called by native code.
    for id in &reach.functions {
        if !down.contexts.contains_key(id) {
            down.any_caller(*id);
            down.run();
        }
    }
    let contexts = std::mem::take(&mut down.contexts);
    let decided = Decided { known, demands: &down.demands };
    let contexts: Vec<(FunctionId, Context)> = contexts.into_iter().collect();
    let mut escape = Escape { unread: facts.unread.clone(), ..Escape::default() };
    for part in in_parallel(workers, contexts.len(), |at| decided.function(contexts[at].0, &contexts[at].1)) {
        escape.join(part);
    }
    for id in reach.functions.iter().filter(|id| !facts.has_environment(**id)) {
        escape.constant.insert(model.functions[*id].node);
    }
    for (symbol, id) in &model.by_symbol {
        if escape.constant.contains(&model.functions[*id].node) {
            escape.captured.entry(*symbol).or_insert(Region::Heap);
        }
    }
    escape
}

/// The graphs of every function, built until no summary changes. The summaries only grow, so the result is the same
/// in any order.
fn summarize(model: &Model<'_>, reach: &Reach, flows: &[Flow]) -> Vec<Built> {
    let mut summaries = vec![Summary::default(); flows.len()];
    let mut built = vec![Built::default(); flows.len()];
    let mut dependents: Vec<BTreeSet<FunctionId>> = vec![BTreeSet::new(); flows.len()];
    // Functions written later or deeper come first: helpers are usually below what uses them.
    let mut pending: BTreeSet<FunctionId> = reach.functions.clone();
    while let Some(id) = pending.pop_last() {
        let mut graph = build(model, &flows[id], &summaries);
        for (callee, _) in &graph.invocations {
            dependents[*callee].insert(id);
        }
        let summary = Summary::new(&mut graph);
        built[id] = graph;
        if summary != summaries[id] {
            summaries[id] = summary;
            pending.extend(&dependents[id]);
        }
    }
    built
}

/// What each function asks of its callers, and of the function that makes it for what it captures: what it stores in an
/// object that it makes in the heap must be there too, and that object is there whatever they do with it.
#[derive(Debug, Default)]
struct Demands {
    places: BTreeMap<FunctionId, BTreeMap<Place, Life>>,
    /// The same for the function that makes it, with what it gives to the functions it captures: code that is not known
    /// may call it, and then no caller says which functions those are.
    captured: BTreeMap<FunctionId, BTreeMap<Place, Life>>,
    /// The functions whose state is in the heap, so the environment it holds must be there too.
    environments: BTreeMap<FunctionId, Reason>,
}

/// What the first phase knows of every function.
#[derive(Clone, Copy)]
struct Known<'m, 'p> {
    model: &'m Model<'p>,
    built: &'m [Built],
    settled: &'m [Settled],
    flows: &'m [Flow],
}

impl Known<'_, '_> {
    /// The functions that make the value of each one.
    fn makers(&self) -> BTreeMap<FunctionId, BTreeSet<FunctionId>> {
        let mut makers: BTreeMap<FunctionId, BTreeSet<FunctionId>> = BTreeMap::new();
        for (maker, flow) in self.flows.iter().enumerate() {
            for (_, made) in made(flow) {
                makers.entry(made).or_default().insert(maker);
            }
        }
        makers
    }

    /// How long the functions that `id` calls ask what it gives them to live, and those it makes what they capture.
    fn demanded(&self, id: FunctionId, demands: &Demands) -> Vec<(Var, Life)> {
        let calls = self.built[id].invocations.iter();
        let calls = calls.filter_map(|(callee, places)| Some((demands.places.get(callee)?, places)));
        let given =
            calls.flat_map(|(asked, places)| places.iter().filter_map(|(place, var)| Some((*var, *asked.get(place)?))));
        let mut out: Vec<(Var, Life)> = given.collect();
        for (value, made) in made(&self.flows[id]) {
            if let Some(reason) = demands.environments.get(&made) {
                out.push((value, (Level::Core, *reason)));
            }
            // Code that is not known may call it, so what it asks of its captures may have no caller to go to.
            for (place, life) in demands.captured.get(&made).into_iter().flatten() {
                // A function whose result must live as long is one that any code may call.
                let place = match place.label {
                    Label::CallbackReturn(holder) | Label::CallbackThrow(holder) => holder.place(),
                    _ => *place,
                };
                let var = self.captured(id, made, place.label);
                let var = if place.content { var.and_then(|var| self.settled[id].content(var)) } else { var };
                out.extend(var.map(|var| (var, *life)));
            }
        }
        out
    }

    /// The node in `maker` of what `made` captures under `label`.
    fn captured(&self, maker: FunctionId, made: FunctionId, label: Label) -> Option<Var> {
        let own = match label {
            Label::Captured(symbol) => self.flows[maker].variables.get(&symbol),
            Label::This if self.model.functions[made].kind == FunctionKind::Arrow => None,
            _ => return None,
        };
        own.or_else(|| self.built[maker].labels.get(&label)).copied()
    }

    /// How long the values of `id` live when its callers ask `context`: what they see outlives the function.
    fn lives(&self, id: FunctionId, context: &Context, demands: &Demands) -> Vec<Life> {
        let nodes = &self.settled[id];
        let mut asked = self.demanded(id, demands);
        for (label, var) in &self.built[id].labels {
            for (place, var) in places(nodes, *label, *var) {
                // A parameter is a variable of the function; only what it holds is the caller's.
                if place.content || !matches!(label, Label::Param(_) | Label::This) {
                    let known = context.levels.get(&place).copied().unwrap_or_default();
                    asked.push((var, higher(known, (Level::Request, Reason::Caller))));
                }
            }
        }
        nodes.lives(asked)
    }
}

/// The function values that `flow` makes.
fn made(flow: &Flow) -> impl Iterator<Item = (Var, FunctionId)> + '_ {
    flow.ops.iter().filter_map(|op| if let Op::Function(value, id) = op { Some((*value, *id)) } else { None })
}

struct Down<'m, 'p> {
    known: Known<'m, 'p>,
    contexts: BTreeMap<FunctionId, Context>,
    demands: Demands,
    callers: BTreeMap<FunctionId, BTreeSet<FunctionId>>,
    makers: BTreeMap<FunctionId, BTreeSet<FunctionId>>,
    pending: BTreeSet<FunctionId>,
}

impl Down<'_, '_> {
    fn start(&mut self, reach: &Reach, handlers: &[(usize, String)], facts: &Facts) {
        let roots = request_roots(self.known.model, handlers);
        for id in &roots {
            self.of_requests(*id);
        }
        if self.known.model.program.thenables.is_some() {
            // The runtime calls the `then` of the objects of the program.
            let then = |id: &&FunctionId| {
                let info = &self.known.model.functions[**id];
                info.name == THEN && info.class.is_some() && !info.is_static
            };
            for id in reach.functions.iter().filter(then).copied().collect::<Vec<_>>() {
                self.any_caller(id);
            }
        }
        let server = served::file_of(self.known.model, SERVE);
        for id in &reach.functions {
            if self.known.model.functions[*id].kind == FunctionKind::Module {
                self.join(*id, &Context { outside: true, ..Context::default() });
            }
            let is_server = Some(self.known.model.functions[*id].node.file) == server;
            for leaked in &self.known.built[*id].leaked {
                if is_server {
                    self.of_requests(*leaked);
                } else if facts.served.iter().all(|served| served.function != *leaked) {
                    self.any_caller(*leaked);
                }
            }
            for exposed in exposed(self.known.model, &self.known.flows[*id], facts) {
                self.any_caller(exposed);
            }
        }
    }

    /// Every place of `id` at `level`.
    fn everywhere(&self, id: FunctionId, level: (Level, Reason)) -> BTreeMap<Place, (Level, Reason)> {
        let places = |label: &Label| [false, true].map(|content| (Place { label: *label, content }, level));
        self.known.built[id].labels.keys().flat_map(places).collect()
    }

    /// Only code of a request calls `id`, and it keeps nothing after it.
    fn of_requests(&mut self, id: FunctionId) {
        let levels = self.everywhere(id, (Level::Request, Reason::Caller));
        self.join(id, &Context { levels, inside: true, outside: false });
    }

    /// Code nothing is known of may call `id`, inside a request or outside.
    fn any_caller(&mut self, id: FunctionId) {
        let levels = self.everywhere(id, (Level::Core, Reason::UnknownCaller));
        self.join(id, &Context { levels, inside: true, outside: true });
    }

    fn join(&mut self, id: FunctionId, asked: &Context) {
        let is_new = !self.contexts.contains_key(&id);
        let context = self.contexts.entry(id).or_default();
        let before = context.clone();
        context.inside |= asked.inside;
        context.outside |= asked.outside;
        for (place, level) in &asked.levels {
            let known = context.levels.entry(*place).or_default();
            *known = higher(*known, *level);
        }
        if is_new || *context != before {
            self.pending.insert(id);
        }
    }

    fn run(&mut self) {
        while let Some(id) = self.pending.pop_first() {
            let context = self.contexts[&id].clone();
            let nodes = &self.known.settled[id];
            let lives = self.known.lives(id, &context, &self.demands);
            self.demand(id, &lives);
            // What a task nothing waits for runs after its first suspension is outside the request.
            let task = self.known.built[id].labels.get(&Label::Task).map(|v| lives[nodes.find(*v)].0);
            let detached = self.known.model.functions[id].is_async && task == Some(Level::Core);
            // Any code may call a function that something in the heap holds.
            for (value, made) in made(&self.known.flows[id]) {
                if lives[nodes.find(value)].0 == Level::Core && !self.known.built[id].leaked.contains(&made) {
                    self.any_caller(made);
                }
            }
            for (callee, places) in &self.known.built[id].invocations {
                let levels = places.iter().map(|(place, var)| (*place, lives[nodes.find(*var)])).collect();
                let asked = Context { levels, inside: context.inside, outside: context.outside || detached };
                self.callers.entry(*callee).or_default().insert(id);
                self.join(*callee, &asked);
            }
        }
    }

    /// Finds what `id` asks of its callers and its makers, when its values live what `known` says.
    fn demand(&mut self, id: FunctionId, known: &[Life]) {
        let (built, nodes, flow) = (&self.known.built[id], &self.known.settled[id], &self.known.flows[id]);
        let mut raised = self.known.demanded(id, &self.demands);
        let cells = flow.captured.iter().map(|symbol| flow.variables[symbol]);
        // The state of a function that waits holds every value of the function, its arguments included.
        let kept = flow.sites.iter().map(|site| site.var).chain(cells).chain(flow.frame);
        raised.extend(kept.map(|var| (var, known[nodes.find(var)])).filter(|(_, (level, _))| *level == Level::Core));
        let asked = |lives: &[Life]| -> BTreeMap<Place, Life> {
            // Where that state is depends on each call: what is asked is where the values are.
            let labels = built.labels.iter().filter(|(_, var)| Some(**var) != flow.frame);
            labels
                .flat_map(|(label, var)| places(nodes, *label, *var))
                .map(|(place, var)| (place, lives[nodes.find(var)]))
                .filter(|(_, (level, _))| *level == Level::Core)
                .collect()
        };
        let places = asked(&nodes.lives(raised.iter().copied()));
        let given = built.labels.iter().filter(|(label, _)| matches!(label, Label::CallbackArgument(..)));
        let given = given.map(|(_, var)| (*var, known[nodes.find(*var)])).filter(|(_, life)| life.0 == Level::Core);
        let own = raised.len();
        raised.extend(given);
        let captured = if raised.len() == own { places.clone() } else { asked(&nodes.lives(raised)) };
        let state = flow.sites.iter().filter(|site| site.kind == AllocationKind::State);
        let kept = state.map(|site| known[nodes.find(site.var)]).find(|(level, _)| *level == Level::Core);
        let is_new = kept.is_some_and(|(_, reason)| self.demands.environments.insert(id, reason).is_none());
        if self.demands.places.get(&id).is_none_or(|before| before.len() != places.len()) {
            self.demands.places.insert(id, places);
            self.pending.extend(self.callers.get(&id).into_iter().flatten());
        }
        if is_new || self.demands.captured.get(&id).is_none_or(|before| before.len() != captured.len()) {
            self.demands.captured.insert(id, captured);
            // One that has no context yet reads what is asked of it when it gets one.
            let makers = self.makers.get(&id).into_iter().flatten();
            self.pending.extend(makers.filter(|maker| self.contexts.contains_key(maker)));
        }
    }
}

/// What the value of `label`, at `var`, and what it holds are.
fn places(nodes: &Settled, label: Label, var: Var) -> impl Iterator<Item = (Place, Var)> {
    let content = nodes.content(var).map(|held| (Place { label, content: true }, held));
    [(Place { label, content: false }, var)].into_iter().chain(content)
}

/// The functions the server calls with a request.
fn request_roots(model: &Model<'_>, handlers: &[(usize, String)]) -> BTreeSet<FunctionId> {
    let exported = handlers.iter().filter_map(|(file, name)| model.export(*file, name));
    exported.filter_map(|symbol| model.function_of(symbol)).collect()
}

/// The methods of the objects a function gives to native code that may keep them and call them.
fn exposed(model: &Model<'_>, flow: &Flow, facts: &Facts) -> Vec<FunctionId> {
    let mut out = Vec::new();
    for op in &flow.ops {
        let Op::Call(call) = op else { continue };
        let kept = |c: &CalleeOp| matches!(c, CalleeOp::Native(native) if native.arguments == Arguments::Kept && !native.calls_none);
        if call.callees.iter().any(kept) {
            for argument in &call.arguments {
                out.extend(facts.all_methods(model, argument.ty));
            }
        }
    }
    out
}

impl Escape {
    /// Adds what was decided for another function.
    fn join(&mut self, part: Self) {
        self.allocations.extend(part.allocations);
        self.captured.extend(part.captured);
        self.constant.extend(part.constant);
        self.kept_rests.extend(part.kept_rests);
        self.functions.extend(part.functions);
    }
}

/// The region of the cell of a captured variable. A closure holds it, so it is never in the frame.
fn cell_region(level: Level, context: &Context) -> Region {
    match (level, context.inside, context.outside) {
        (Level::Core, ..) | (_, false, _) => Region::Heap,
        (_, true, false) => Region::Arena,
        (_, true, true) => Region::Both,
    }
}

/// What the second phase leaves to decide the region of every allocation.
struct Decided<'m, 'p> {
    known: Known<'m, 'p>,
    demands: &'m Demands,
}

impl Decided<'_, '_> {
    /// The regions of what the function `id` makes when its callers ask `context`.
    fn function(&self, id: FunctionId, context: &Context) -> Escape {
        let mut escape = Escape::default();
        let Known { model, built, settled, flows } = self.known;
        let (flow, built, nodes) = (&flows[id], &built[id], &settled[id]);
        let lives = self.known.lives(id, context, self.demands);
        for site in &flow.sites {
            let (region, reason) = placed(site, lives[nodes.find(site.var)], context, built);
            escape.allocations.insert((site.node, site.kind), Allocation { function: id, region, reason });
        }
        for symbol in &flow.captured {
            let (level, _) = lives[nodes.find(flow.variables[symbol])];
            escape.captured.insert(*symbol, cell_region(level, context));
        }
        let info = &model.functions[id];
        let rest = lower_calls::rest_position(model, id).and_then(|at| built.labels.get(&Label::Param(at)));
        if rest.is_some_and(|rest| lives[nodes.find(*rest)].0 == Level::Core) {
            escape.kept_rests.insert(info.node);
        }
        let depends = escape.allocations.values().any(|allocation| allocation.region == Region::Both);
        let versions = match (depends, info.size < MAX_SIZE_COMPILED_TWICE) {
            (false, _) => Versions::One,
            (true, true) => Versions::Two,
            (true, false) => Versions::Branch,
        };
        escape.functions.insert(id, Runs { inside: context.inside, outside: context.outside, versions });
        escape
    }
}

/// Where what `site` makes goes when it must live what `life` says, and why.
fn placed(site: &SiteOp, (level, reason): Life, context: &Context, built: &Built) -> (Region, Reason) {
    let fits = level == Level::Frame && site.kind.has_fixed_size() && !site.in_loop;
    // The frame is for what only variables and arguments hold (009: a store of a pointer to it is an error).
    let held = fits && built.graph.is_held(site.var);
    match level {
        _ if fits && !held => (Region::Stack, Reason::Local),
        Level::Core => (Region::Heap, reason),
        _ if !context.inside => (Region::Heap, Reason::OutsideRequest),
        _ => {
            let region = if context.outside { Region::Both } else { Region::Arena };
            let reason = match level {
                Level::Frame if held => Reason::Stored,
                Level::Frame => Reason::Size,
                _ => reason,
            };
            (region, reason)
        }
    }
}
