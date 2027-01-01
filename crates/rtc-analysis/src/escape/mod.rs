//! Escape analysis (`contracts/escape-rules.md`): where each allocation of the program lives.
//! The first phase summarizes every function bottom up: how the values its callers see reach each other and what
//! must outlive a request. The second goes from the entry points down and gives each function the longest life any
//! caller asks of what it returns or stores, and whether it runs inside a request, outside, or both.

pub mod build;
pub mod facts;
pub mod forms;
mod generators;
pub mod graph;
mod held;
mod kept;
mod lower;
mod lower_calls;
pub mod ops;
mod patterns;
mod rests;
mod settled;
mod summaries;
pub mod summary;
mod unset;
pub mod versions;

use std::collections::{BTreeMap, BTreeSet};

use rtc_types::ir::SymbolId;

use crate::Options;
use crate::escape::build::{Built, Following, Invoked, MAX_FUNCTIONS_FOLLOWED};
use crate::escape::facts::Facts;
use crate::escape::forms::Forms;
use crate::escape::graph::{Label, Level, Life, Place, Reason, Var};
use crate::escape::ops::{AllocationKind, CalleeOp, Flow, Op, SiteOp};
use crate::escape::settled::Settled;
use crate::escape::versions::{ForRequests, Versions as Doubled};
use crate::graph::{components, targets_first};
use crate::model::{FunctionId, FunctionKind, Model, Node};
use crate::mono::{Mono, THEN};
use crate::natives::{Arguments, Calls, Native};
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
    /// parameter elsewhere makes the array without knowing which function it is for, so the function takes it to the
    /// heap.
    pub kept_rests: BTreeSet<Node>,
    /// Where each function runs.
    pub functions: BTreeMap<FunctionId, Runs>,
    /// The functions with a version for the calls of a request.
    pub for_requests: ForRequests,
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

/// Analyses the functions `reach` found. `handlers` are the exports the server calls with a request, each a file and a
/// name; `options` what else the build knows; `mono` has the types that the program gives to its generic code;
/// `workers` reads the functions.
#[must_use]
pub fn analyze(
    model: &Model<'_>,
    reach: &Reach,
    handlers: &[(usize, String)],
    options: &Options,
    mono: &Mono,
    workers: &dyn Workers,
) -> Escape {
    analyze_following(model, reach, handlers, options, mono, workers, MAX_FUNCTIONS_FOLLOWED)
}

/// The same when a call of a value follows at most `most` functions of others.
#[must_use]
pub fn analyze_following(
    model: &Model<'_>,
    reach: &Reach,
    handlers: &[(usize, String)],
    options: &Options,
    mono: &Mono,
    workers: &dyn Workers,
    most: usize,
) -> Escape {
    let facts = Facts::new(model, reach, options);
    let mut flows = in_parallel(workers, model.functions.len(), |id| {
        if reach.functions.contains(&id) { lower::lower(model, &facts, id) } else { Flow::default() }
    });
    let served: BTreeSet<FunctionId> = facts.served.iter().map(|served| served.function).collect();
    let mut order = Order::new(&flows);
    let forms = Forms::new((model, mono), &facts, &mut flows);
    let roots = request_roots(model, handlers).into_iter().chain(served.iter().copied()).collect();
    let following = Following { served, forms, most, roots };
    let built = summaries::summarize(model, reach, &flows, (&following, &order), workers);
    let doubled = Doubled::new(model, reach, &flows);
    let (built, flows) = (doubled.extended(built), doubled.extended(flows));
    order.extend(&doubled);
    let settled = in_parallel(workers, built.len(), |id| Settled::new(&built[id].graph));
    let known = Known { model, built: &built, settled: &settled, flows: &flows, doubled: &doubled };
    let mut down = Down {
        known,
        contexts: BTreeMap::new(),
        demands: Demands::default(),
        callers: BTreeMap::new(),
        makers: known.makers(),
        order: &order,
        pending: BTreeSet::new(),
        open: BTreeSet::new(),
        served: following.served.clone(),
    };
    down.start(reach, handlers, &facts);
    down.run();
    // A function nothing here calls is called by native code. Those that it calls come after it: they have a caller.
    for id in order.functions.iter().rev().filter(|id| reach.functions.contains(id)) {
        let for_requests = doubled.for_requests(*id);
        if !down.contexts.contains_key(id) && for_requests.is_none_or(|id| !down.contexts.contains_key(&id)) {
            down.any_caller(*id);
            down.run();
        }
    }
    let contexts = std::mem::take(&mut down.contexts);
    let decided = Decided { known, demands: &down.demands };
    let contexts: Vec<(FunctionId, Context)> = contexts.into_iter().collect();
    let two: BTreeSet<FunctionId> = doubled.with_both(contexts.iter().map(|(id, _)| *id));
    let mut escape = Escape { unread: facts.unread.clone(), ..Escape::default() };
    for part in in_parallel(workers, contexts.len(), |at| decided.version(&contexts[at], &two)) {
        escape.join(part);
    }
    escape.for_requests.functions = two;
    escape.keep_constants(model, &facts);
    escape
}

impl Escape {
    /// Notes the functions without an environment, which the program has made already, and the names that hold them.
    fn keep_constants(&mut self, model: &Model<'_>, facts: &Facts) {
        // Also those that nothing calls: another one that nothing calls may name them, and where it is made it
        // captures them.
        for id in (0..model.functions.len()).filter(|id| !facts.has_environment(*id)) {
            self.constant.insert(model.functions[id].node);
        }
        for (symbol, id) in &model.by_symbol {
            if self.constant.contains(&model.functions[*id].node) {
                self.captured.entry(*symbol).or_insert(Region::Heap);
            }
        }
    }
}

/// The functions in the order in which their summaries are made: those that a function names in its code come before
/// it, and those that name each other in a circle are together.
struct Order {
    functions: Vec<FunctionId>,
    /// The place of each function in the order.
    places: Vec<usize>,
    /// The circle of each function.
    circles: Vec<usize>,
    /// The functions that each one names in its code.
    named: Vec<Vec<FunctionId>>,
}

impl Order {
    fn new(flows: &[Flow]) -> Self {
        let named = |op: &Op| match op {
            Op::Function(_, id) => vec![*id],
            Op::Call(call) => {
                let known = call.callees.iter().filter_map(|callee| match callee {
                    CalleeOp::Functions(ids) => Some(ids),
                    _ => None,
                });
                known.flatten().copied().collect()
            }
            _ => Vec::new(),
        };
        let edges: Vec<Vec<FunctionId>> = flows.iter().map(|flow| flow.ops.iter().flat_map(named).collect()).collect();
        let circles = components(&edges);
        let mut functions = targets_first(&edges);
        functions.sort_by_key(|id| std::cmp::Reverse(circles[*id]));
        let mut places = vec![0; flows.len()];
        for (place, id) in functions.iter().enumerate() {
            places[*id] = place;
        }
        Self { functions, places, circles, named: edges }
    }

    /// Puts each version after its function.
    fn extend(&mut self, doubled: &Doubled) {
        self.circles = doubled.extended(std::mem::take(&mut self.circles));
        let with_version = |id: &FunctionId| [Some(*id), doubled.for_requests(*id)];
        self.functions = self.functions.iter().flat_map(with_version).flatten().collect();
        self.places = vec![0; self.functions.len()];
        for (place, id) in self.functions.iter().enumerate() {
            self.places[*id] = place;
        }
    }

    /// Takes the next of `pending`, which are places, after the one at `last`: the rest of a circle comes before its
    /// first functions again, so that each round of it has what all of them changed.
    fn take(&self, pending: &mut BTreeSet<usize>, last: usize) -> Option<usize> {
        let first = *pending.first()?;
        let circle = |place: usize| self.circles[self.functions[place]];
        let after = pending.range(last + 1..).next().copied();
        let next = after.filter(|after| circle(*after) == circle(first)).unwrap_or(first);
        pending.remove(&next);
        Some(next)
    }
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
    /// The functions that code not seen here may call: any code, or the server.
    unseen: BTreeSet<FunctionId>,
    /// The calls, by their function and their place in its invocations, that ask a function with two versions for
    /// something that outlives the request.
    longer: BTreeSet<(FunctionId, usize)>,
}

/// What the first phase knows of every function.
#[derive(Clone, Copy)]
struct Known<'m, 'p> {
    model: &'m Model<'p>,
    built: &'m [Built],
    settled: &'m [Settled],
    flows: &'m [Flow],
    doubled: &'m Doubled,
}

impl Known<'_, '_> {
    /// What the call `invoked`, at the place `at` of those of `id`, runs: the version for requests of a function that
    /// has it while the call asks for nothing longer.
    fn callee(&self, (id, at): (FunctionId, usize), invoked: &Invoked, demands: &Demands) -> FunctionId {
        let version = self.doubled.for_requests(invoked.function);
        let version = version.filter(|_| invoked.node.is_some() && !demands.longer.contains(&(id, at)));
        version.unwrap_or(invoked.function)
    }

    /// Whether `id` makes something on the heap because its callers ask for `levels`.
    fn makes_longer(&self, id: FunctionId, levels: &BTreeMap<Place, Life>, demands: &Demands) -> bool {
        let context = Context { levels: levels.clone(), inside: true, outside: false };
        let lives = self.lives(id, &context, &self.demanded(id, demands));
        let nodes = &self.settled[id];
        self.flows[id].sites.iter().any(|site| site.kind.life(lives[nodes.find(site.var)]).0 == Level::Core)
    }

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
        let calls = self.built[id].invocations.iter().enumerate();
        let calls = calls.filter_map(|(at, invoked)| {
            Some((demands.places.get(&self.callee((id, at), invoked, demands))?, &invoked.places))
        });
        let given =
            calls.flat_map(|(asked, places)| places.iter().filter_map(|(place, var)| Some((*var, *asked.get(place)?))));
        let mut out: Vec<(Var, Life)> = given.collect();
        for (value, made) in made(&self.flows[id]) {
            if let Some(reason) = demands.environments.get(&made) {
                out.push((value, Life::of_all(Level::Core, *reason)));
            }
            // Code that is not known may call it, so what it asks of its captures may have no caller to go to.
            for (place, life) in demands.captured.get(&made).into_iter().flatten() {
                // A function whose result must live as long, also a text and nothing else, is one that any code may
                // call. Who calls `made` here has that call too, and finds what the function gives.
                let (place, life) = match place.label {
                    Label::CallbackReturn(..) | Label::CallbackThrow(..) if !demands.unseen.contains(&made) => continue,
                    Label::CallbackReturn(holder, _) | Label::CallbackThrow(holder, _) => {
                        (holder.first_place(), life.together())
                    }
                    _ => (*place, *life),
                };
                let var = self.captured(id, made, place.label);
                let var = if place.content { var.and_then(|var| self.settled[id].content(var)) } else { var };
                out.extend(var.map(|var| (var, life)));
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

    /// How long the values of `id` live when its callers ask `context` and the functions that it calls and makes ask
    /// `demanded`: what the callers see outlives the function.
    fn lives(&self, id: FunctionId, context: &Context, demanded: &[(Var, Life)]) -> Vec<Life> {
        let nodes = &self.settled[id];
        let mut asked = demanded.to_vec();
        for (label, var) in &self.built[id].labels {
            for (place, var) in places(nodes, *label, *var) {
                // A parameter is a variable of the function; only what it holds is the caller's.
                if place.content || !matches!(label, Label::Param(_) | Label::This) {
                    let known = context.levels.get(&place).copied().unwrap_or_default();
                    asked.push((var, known.longer(Life::of_all(Level::Request, Reason::Caller))));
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
    order: &'m Order,
    /// The places in the order of the functions that something new is asked of.
    pending: BTreeSet<usize>,
    /// The functions that code nothing is known of may call.
    open: BTreeSet<FunctionId>,
    /// The functions that only the server calls, whoever has them.
    served: BTreeSet<FunctionId>,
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
                self.any_caller_of_given(*id);
            }
            let is_server = Some(self.known.model.functions[*id].node.file) == server;
            for leaked in &self.known.built[*id].leaked {
                if is_server {
                    self.of_requests(*leaked);
                } else if !self.served.contains(leaked) {
                    self.any_caller(*leaked);
                }
            }
            for exposed in exposed(self.known.model, &self.known.flows[*id], facts) {
                self.any_caller(exposed);
            }
        }
    }

    /// Every place of `id` at `level`.
    fn everywhere(&self, id: FunctionId, level: Level, reason: Reason) -> BTreeMap<Place, Life> {
        let life = Life::of_all(level, reason);
        let places = |label: &Label| [false, true].map(|content| (Place { label: *label, content }, life));
        self.known.built[id].labels.keys().flat_map(places).collect()
    }

    /// Only code of a request calls `id`, and it keeps nothing after it.
    fn of_requests(&mut self, id: FunctionId) {
        self.is_unseen(id);
        let levels = self.everywhere(id, Level::Request, Reason::Caller);
        self.join(id, &Context { levels, inside: true, outside: false });
        self.any_caller_of_given(id);
    }

    /// Code nothing is known of may call `id`, inside a request or outside, and the functions that it gets from it.
    fn any_caller(&mut self, id: FunctionId) {
        if !self.open.insert(id) {
            return;
        }
        self.is_unseen(id);
        let levels = self.everywhere(id, Level::Core, Reason::UnknownCaller);
        self.join(id, &Context { levels, inside: true, outside: true });
        self.any_caller_of_given(id);
    }

    /// Notes that code not seen here may call `id`, which asks more of the functions that make it.
    fn is_unseen(&mut self, id: FunctionId) {
        if self.demands.unseen.insert(id) {
            let makers = self.makers.get(&id).into_iter().flatten();
            let known = makers.filter(|maker| self.contexts.contains_key(maker));
            self.pending.extend(known.map(|maker| self.order.places[*maker]));
        }
    }

    /// Code nothing is known of may call the functions that `id` gives to its callers.
    fn any_caller_of_given(&mut self, id: FunctionId) {
        let built = self.known.built;
        for given in &built[id].given {
            if !self.served.contains(given) {
                self.any_caller(*given);
            }
        }
    }

    fn join(&mut self, id: FunctionId, asked: &Context) {
        let mut is_new = !self.contexts.contains_key(&id);
        let context = self.contexts.entry(id).or_default();
        for (runs, asked) in [(&mut context.inside, asked.inside), (&mut context.outside, asked.outside)] {
            is_new |= asked && !std::mem::replace(runs, *runs || asked);
        }
        for (place, level) in &asked.levels {
            let known = context.levels.entry(*place).or_default();
            let longer = known.longer(*level);
            is_new |= std::mem::replace(known, longer) != longer;
        }
        if is_new {
            self.pending.insert(self.order.places[id]);
        }
    }

    fn run(&mut self) {
        // From who calls to who is called, and again from the start for what the last ones asked of the first: a
        // function gets most of what its callers ask before its turn.
        let mut last = self.order.functions.len();
        while let Some(place) = self.pending.range(..last).next_back().or_else(|| self.pending.last()).copied() {
            self.pending.remove(&place);
            last = place;
            let id = self.order.functions[place];
            let context = self.contexts[&id].clone();
            let nodes = &self.known.settled[id];
            let demanded = self.known.demanded(id, &self.demands);
            let lives = self.known.lives(id, &context, &demanded);
            self.demand(id, &lives, demanded);
            // What a task nothing waits for runs after its first suspension is outside the request.
            let task = self.known.built[id].labels.get(&Label::Task).map(|v| lives[nodes.find(*v)].all.0);
            let detached =
                self.known.model.functions[self.known.doubled.source(id)].is_async && task == Some(Level::Core);
            // Any code may call a function that something in the heap holds.
            for (value, made) in made(&self.known.flows[id]) {
                if lives[nodes.find(value)].all.0 == Level::Core && !self.known.built[id].leaked.contains(&made) {
                    self.any_caller(made);
                }
            }
            for (at, invoked) in self.known.built[id].invocations.iter().enumerate() {
                let places = invoked.places.iter();
                let levels = places.map(|(place, var)| (*place, lives[nodes.find(*var)])).collect();
                let callee = self.version((id, at), invoked, &levels);
                let asked = Context { levels, inside: context.inside, outside: context.outside || detached };
                self.callers.entry(callee).or_default().insert(id);
                self.join(callee, &asked);
            }
        }
    }

    /// What the call `invoked` runs, when its values live what `levels` says. A call that goes to the usual version
    /// asks again for what that one needs.
    fn version(&mut self, of: (FunctionId, usize), invoked: &Invoked, levels: &BTreeMap<Place, Life>) -> FunctionId {
        let callee = self.known.callee(of, invoked, &self.demands);
        if callee == invoked.function || !self.known.makes_longer(callee, levels, &self.demands) {
            return callee;
        }
        self.demands.longer.insert(of);
        self.pending.insert(self.order.places[of.0]);
        invoked.function
    }

    /// Finds what `id` asks of its callers and its makers, when its values live what `known` says and the functions that
    /// it calls and makes ask `raised`.
    fn demand(&mut self, id: FunctionId, known: &[Life], mut raised: Vec<(Var, Life)>) {
        let (built, nodes, flow) = (&self.known.built[id], &self.known.settled[id], &self.known.flows[id]);
        let cells = flow.captured.iter().map(|symbol| flow.variables[symbol]);
        // The state of a function that waits holds every value of the function, its arguments included.
        let kept = flow.sites.iter().map(|site| site.var).chain(cells).chain(flow.frame);
        raised.extend(kept.filter_map(|var| Some((var, known[nodes.find(var)].of_core()?))));
        let asked = |lives: &[Life]| -> BTreeMap<Place, Life> {
            // Where that state is depends on each call: what is asked is where the values are.
            let labels = built.labels.iter().filter(|(_, var)| Some(**var) != flow.frame);
            labels
                .flat_map(|(label, var)| places(nodes, *label, *var))
                .filter_map(|(place, var)| Some((place, lives[nodes.find(var)].of_core()?)))
                .collect()
        };
        let places = asked(&nodes.lives(raised.iter().copied()));
        let given = built.labels.iter().filter(|(label, _)| matches!(label, Label::CallbackArgument(..)));
        let given = given.filter_map(|(_, var)| Some((*var, known[nodes.find(*var)].of_core()?)));
        let own = raised.len();
        raised.extend(given);
        let captured = if raised.len() == own { places.clone() } else { asked(&nodes.lives(raised)) };
        let state = flow.sites.iter().filter(|site| site.kind == AllocationKind::State);
        let kept = state.map(|site| known[nodes.find(site.var)].all).find(|(level, _)| *level == Level::Core);
        let is_new = kept.is_some_and(|(_, reason)| self.demands.environments.insert(id, reason).is_none());
        let in_order = |id: &FunctionId| self.order.places[*id];
        if self.demands.places.get(&id).is_none_or(|before| size_of(before) != size_of(&places)) {
            self.demands.places.insert(id, places);
            self.pending.extend(self.callers.get(&id).into_iter().flatten().map(in_order));
        }
        if is_new || self.demands.captured.get(&id).is_none_or(|before| size_of(before) != size_of(&captured)) {
            self.demands.captured.insert(id, captured);
            // One that has no context yet reads what is asked of it when it gets one.
            let makers = self.makers.get(&id).into_iter().flatten();
            self.pending.extend(makers.filter(|maker| self.contexts.contains_key(maker)).map(in_order));
        }
    }
}

/// How much `asked` asks, which only grows: more places, and in one of them all the values where it was the texts.
fn size_of(asked: &BTreeMap<Place, Life>) -> usize {
    asked.len() + asked.values().filter(|life| life.all.0 == Level::Core).count()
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
        let calls_any = |native: &Native| native.arguments == Arguments::Kept && native.calls == Calls::Anything;
        let kept = |callee: &CalleeOp| matches!(callee, CalleeOp::Native(native) if calls_any(native));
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
        self.for_requests.allocations.extend(part.for_requests.allocations);
        self.for_requests.calls.extend(part.for_requests.calls);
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
    /// The decisions for `id`, a function or its version for requests, when its callers ask `context`. When every call
    /// of a function runs the version for requests, and it is not one of `two`, that version is the function.
    fn version(&self, (id, context): &(FunctionId, Context), two: &BTreeSet<FunctionId>) -> Escape {
        let mut escape = self.function(*id, context);
        let doubled = self.known.doubled;
        let is_apart = doubled.is_for_requests(*id) && two.contains(&doubled.source(*id));
        if is_apart {
            let allocations = std::mem::take(&mut escape.allocations);
            escape = Escape { kept_rests: escape.kept_rests, ..Escape::default() };
            escape.for_requests.allocations = allocations;
        }
        for (at, invoked) in self.known.built[*id].invocations.iter().enumerate() {
            let is_shorter = self.known.callee((*id, at), invoked, self.demands) != invoked.function;
            let node = invoked.node.filter(|_| is_shorter && two.contains(&invoked.function));
            escape.for_requests.calls.extend(node.map(|node| (is_apart, node)));
        }
        escape
    }

    /// The regions of what the function `id` makes when its callers ask `context`.
    fn function(&self, id: FunctionId, context: &Context) -> Escape {
        let mut escape = Escape::default();
        let Known { model, built, settled, flows, doubled } = self.known;
        let (flow, built, nodes, function) = (&flows[id], &built[id], &settled[id], doubled.source(id));
        let lives = self.known.lives(id, context, &self.known.demanded(id, self.demands));
        for site in &flow.sites {
            let (region, reason) = placed(site, site.kind.life(lives[nodes.find(site.var)]), context, built);
            escape.allocations.insert((site.node, site.kind), Allocation { function, region, reason });
        }
        for symbol in &flow.captured {
            let (level, _) = lives[nodes.find(flow.variables[symbol])].all;
            escape.captured.insert(*symbol, cell_region(level, context));
        }
        let info = &model.functions[function];
        let rest = rests::rest_position(model, function).and_then(|at| built.labels.get(&Label::Param(at)));
        if rest.is_some_and(|rest| lives[nodes.find(*rest)].all.0 == Level::Core) {
            escape.kept_rests.insert(info.node);
        }
        let depends = escape.allocations.values().any(|allocation| allocation.region == Region::Both);
        let versions = match (depends, info.size < MAX_SIZE_COMPILED_TWICE) {
            (false, _) => Versions::One,
            (true, true) => Versions::Two,
            (true, false) => Versions::Branch,
        };
        escape.functions.insert(function, Runs { inside: context.inside, outside: context.outside, versions });
        escape
    }
}

/// Where what `site` makes goes when it must live as long as `level`, and why.
fn placed(site: &SiteOp, (level, reason): (Level, Reason), context: &Context, built: &Built) -> (Region, Reason) {
    let fits = level == Level::Frame && site.kind.has_fixed_size() && !site.in_loop;
    // The frame is for what only variables and arguments hold (a store of a pointer to it is an error).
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
