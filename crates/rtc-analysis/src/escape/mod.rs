//! Escape analysis (008 FR-003 to FR-005, `contracts/escape-rules.md`): where each allocation of the program lives.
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
pub mod summary;

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{Expr, ModuleDecl, ModuleItem, Prop, PropOrSpread};
use rtc_types::ir::SymbolId;

use crate::escape::build::{Built, build};
use crate::escape::facts::Facts;
use crate::escape::graph::{Label, Level, Place, Reason, higher};
use crate::escape::ops::{AllocationKind, CalleeOp, Flow, Op};
use crate::escape::summary::Summary;
use crate::model::{Body, FunctionId, FunctionKind, Model, Node, key_name, peel};
use crate::mono::THEN;
use crate::natives::Arguments;
use crate::parallel::{Workers, in_parallel};
use crate::reach::Reach;

/// The size under which a function that runs inside and outside requests is compiled twice (cost rule of
/// `contracts/escape-rules.md`).
pub const MAX_SIZE_COMPILED_TWICE: u32 = 200;

/// The member of the default export of an entry module that handles requests (014 FR-001).
const HANDLER: &str = "fetch";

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
}

/// What the callers ask of a function.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Context {
    levels: BTreeMap<Place, (Level, Reason)>,
    inside: bool,
    outside: bool,
}

/// Analyses the functions `reach` found. `handlers` are the exports the server calls with a request, each a file and
/// a name, besides the `fetch` of the default export of an entry; `nocapture` the native functions that keep none of
/// their arguments; `workers` reads the functions.
#[must_use]
pub fn analyze(
    model: &Model<'_>,
    reach: &Reach,
    handlers: &[(usize, String)],
    nocapture: BTreeSet<String>,
    workers: &dyn Workers,
) -> Escape {
    let facts = Facts::new(model, reach, nocapture);
    let flows = in_parallel(workers, model.functions.len(), |id| {
        if reach.functions.contains(&id) { lower::lower(model, &facts, id) } else { Flow::default() }
    });
    let built = summarize(model, reach, &flows);
    let mut down = Down {
        model,
        built: &built,
        flows: &flows,
        contexts: BTreeMap::new(),
        demands: BTreeMap::new(),
        callers: BTreeMap::new(),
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
    let mut escape = decide(model, &flows, &built, (&contexts, &down.demands));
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

/// What each function asks of its callers: what it stores in an object that it makes in the heap must be there too,
/// and that object is there whatever the caller does with it.
type Demands = BTreeMap<FunctionId, BTreeMap<Place, (Level, Reason)>>;

struct Down<'m, 'p> {
    model: &'m Model<'p>,
    built: &'m [Built],
    flows: &'m [Flow],
    contexts: BTreeMap<FunctionId, Context>,
    demands: Demands,
    callers: BTreeMap<FunctionId, BTreeSet<FunctionId>>,
    pending: BTreeSet<FunctionId>,
}

impl Down<'_, '_> {
    fn start(&mut self, reach: &Reach, handlers: &[(usize, String)], facts: &Facts) {
        let roots = request_roots(self.model, handlers);
        for id in &roots {
            let levels = self.everywhere(*id, (Level::Request, Reason::Caller));
            self.join(*id, &Context { levels, inside: true, outside: false });
        }
        if self.model.program.thenables.is_some() {
            // The runtime calls the `then` of the objects of the program.
            let then = |id: &&FunctionId| {
                let info = &self.model.functions[**id];
                info.name == THEN && info.class.is_some() && !info.is_static
            };
            for id in reach.functions.iter().filter(then).copied().collect::<Vec<_>>() {
                self.any_caller(id);
            }
        }
        let called = self.model.uses.iter().flat_map(|u| &u.members).any(|m| m.name == HANDLER);
        for id in &reach.functions {
            if self.model.functions[*id].kind == FunctionKind::Module {
                self.join(*id, &Context { outside: true, ..Context::default() });
            }
            for leaked in &self.built[*id].leaked {
                if called || !roots.contains(leaked) {
                    self.any_caller(*leaked);
                }
            }
            for exposed in exposed(self.model, &self.flows[*id], facts) {
                self.any_caller(exposed);
            }
        }
    }

    /// Every place of `id` at `level`.
    fn everywhere(&self, id: FunctionId, level: (Level, Reason)) -> BTreeMap<Place, (Level, Reason)> {
        let places = |label: &Label| [false, true].map(|content| (Place { label: *label, content }, level));
        self.built[id].labels.keys().flat_map(places).collect()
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
            let (levels, graph) = levels(&self.built[id], &context, &self.demands);
            self.demand(id, &levels, &graph);
            // What a task nothing waits for runs after its first suspension is outside the request.
            let task = self.built[id].labels.get(&Label::Task).map(|v| levels[graph.find(*v)].0);
            let detached = self.model.functions[id].is_async && task == Some(Level::Core);
            for (callee, places) in &self.built[id].invocations {
                let levels = places.iter().map(|(place, node)| (*place, levels[graph.find(*node)])).collect();
                let asked = Context { levels, inside: context.inside, outside: context.outside || detached };
                self.callers.entry(*callee).or_default().insert(id);
                self.join(*callee, &asked);
            }
        }
    }

    /// Finds what `id` asks of its callers, with the values of its graph at `levels`.
    fn demand(&mut self, id: FunctionId, levels: &[(Level, Reason)], known: &graph::Graph) {
        let (built, flow) = (&self.built[id], &self.flows[id]);
        let mut graph = built.graph.clone();
        raise_demanded(&mut graph, built, &self.demands);
        let cells = flow.captured.iter().map(|symbol| flow.variables[symbol]);
        // The state of a function that waits holds every value of the function, its arguments included.
        for var in flow.sites.iter().map(|site| site.var).chain(cells).chain(flow.frame) {
            let (level, reason) = levels[known.find(var)];
            if level == Level::Core {
                graph.raise(var, level, reason);
            }
        }
        let mut asked = BTreeMap::new();
        // Where that state is depends on each call: what is asked is where the values are.
        for (label, var) in built.labels.iter().filter(|(_, var)| Some(**var) != flow.frame) {
            for content in [false, true] {
                let node = if content { graph.content(*var) } else { *var };
                asked.insert(Place { label: *label, content }, node);
            }
        }
        let levels = graph.levels();
        let asked = asked.into_iter().map(|(place, node)| (place, levels[graph.find(node)]));
        let asked: BTreeMap<_, _> = asked.filter(|(_, (level, _))| *level == Level::Core).collect();
        if self.demands.get(&id).is_none_or(|before| before.len() != asked.len()) {
            self.demands.insert(id, asked);
            self.pending.extend(self.callers.get(&id).into_iter().flatten());
        }
    }
}

/// Raises what `built` gives to the functions it calls to the level they ask for.
fn raise_demanded(graph: &mut graph::Graph, built: &Built, demands: &Demands) {
    for (callee, places) in &built.invocations {
        let Some(asked) = demands.get(callee) else { continue };
        for (place, node) in places {
            if let Some((level, reason)) = asked.get(place) {
                graph.raise(*node, *level, *reason);
            }
        }
    }
}

/// The levels of the graph of a function when its callers ask `context`: what they see outlives the function.
fn levels(built: &Built, context: &Context, demands: &Demands) -> (Vec<(Level, Reason)>, graph::Graph) {
    let mut graph = built.graph.clone();
    raise_demanded(&mut graph, built, demands);
    for (label, var) in &built.labels {
        for content in [false, true] {
            // A parameter is a variable of the function; only what it holds is the caller's.
            if !content && matches!(label, Label::Param(_) | Label::This) {
                continue;
            }
            let asked = context.levels.get(&Place { label: *label, content }).copied().unwrap_or_default();
            let (level, reason) = higher(asked, (Level::Request, Reason::Caller));
            let node = if content { graph.content(*var) } else { *var };
            graph.raise(node, level, reason);
        }
    }
    (graph.levels(), graph)
}

/// The functions the server calls with a request.
fn request_roots(model: &Model<'_>, handlers: &[(usize, String)]) -> BTreeSet<FunctionId> {
    let exported = handlers
        .iter()
        .filter_map(|(file, name)| model.export(*file, name).and_then(|symbol| model.function_of(symbol)));
    let mut roots: BTreeSet<FunctionId> = exported.collect();
    for file in &model.program.entries {
        let Some(module) = model.modules.get(file) else { continue };
        let Body::Module(ast) = model.functions[*module].body else { continue };
        for item in &ast.body {
            if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) = item
                && let Expr::Object(object) = peel(&export.expr)
            {
                roots.extend(object.props.iter().filter_map(|prop| handler(model, *file, prop)));
            }
        }
    }
    roots
}

/// The function a property named `fetch` holds.
fn handler(model: &Model<'_>, file: usize, prop: &PropOrSpread) -> Option<FunctionId> {
    let PropOrSpread::Prop(prop) = prop else { return None };
    let (key, node) = match prop.as_ref() {
        Prop::Method(method) => (&method.key, Node::new(file, method.function.span)),
        Prop::KeyValue(kv) => (
            &kv.key,
            match peel(&kv.value) {
                Expr::Arrow(arrow) => Node::new(file, arrow.span),
                Expr::Fn(f) => Node::new(file, f.function.span),
                _ => return None,
            },
        ),
        _ => return None,
    };
    let is_handler = key_name(model, file, key).as_deref() == Some(HANDLER);
    if is_handler { model.function_at(node) } else { None }
}

/// The methods of the objects a function gives to native code that may keep them, which may call them.
fn exposed(model: &Model<'_>, flow: &Flow, facts: &Facts) -> Vec<FunctionId> {
    let mut out = Vec::new();
    for op in &flow.ops {
        let Op::Call(call) = op else { continue };
        let kept = |c: &CalleeOp| matches!(c, CalleeOp::Native(native) if native.arguments == Arguments::Kept);
        if call.callees.iter().any(kept) {
            for argument in &call.arguments {
                out.extend(facts.all_methods(model, argument.ty));
            }
        }
    }
    out
}

/// The region of every allocation.
fn decide(
    model: &Model<'_>,
    flows: &[Flow],
    built: &[Built],
    (contexts, demands): (&BTreeMap<FunctionId, Context>, &Demands),
) -> Escape {
    let mut escape = Escape::default();
    for (id, context) in contexts {
        let (levels, graph) = levels(&built[*id], context, demands);
        let mut depends = false;
        for site in &flows[*id].sites {
            let (level, reason) = levels[graph.find(site.var)];
            let fits = level == Level::Frame && site.kind.has_fixed_size() && !site.in_loop;
            // The frame is for what only variables and arguments hold (009: a store of a pointer to it is an error).
            let held = fits && graph.is_held(site.var);
            let in_frame = fits && !held;
            let (region, reason) = match level {
                _ if in_frame => (Region::Stack, Reason::Local),
                Level::Core => (Region::Heap, reason),
                _ if !context.inside => (Region::Heap, Reason::OutsideRequest),
                _ => {
                    depends |= context.outside;
                    let region = if context.outside { Region::Both } else { Region::Arena };
                    (
                        region,
                        match level {
                            Level::Frame if held => Reason::Stored,
                            Level::Frame => Reason::Size,
                            _ => reason,
                        },
                    )
                }
            };
            escape.allocations.insert((site.node, site.kind), Allocation { function: *id, region, reason });
        }
        for symbol in &flows[*id].captured {
            // A closure holds it, so it is never in the frame.
            let (level, _) = levels[graph.find(flows[*id].variables[symbol])];
            let region = match (level, context.inside, context.outside) {
                (Level::Core, ..) | (_, false, _) => Region::Heap,
                (_, true, false) => Region::Arena,
                (_, true, true) => Region::Both,
            };
            escape.captured.insert(*symbol, region);
        }
        let rest = lower_calls::rest_position(model, *id).and_then(|at| built[*id].labels.get(&Label::Param(at)));
        if rest.is_some_and(|rest| levels[graph.find(*rest)].0 == Level::Core) {
            escape.kept_rests.insert(model.functions[*id].node);
        }
        let versions = match (depends, model.functions[*id].size < MAX_SIZE_COMPILED_TWICE) {
            (false, _) => Versions::One,
            (true, true) => Versions::Two,
            (true, false) => Versions::Branch,
        };
        let (inside, outside) = (context.inside, context.outside);
        escape.functions.insert(*id, Runs { inside, outside, versions });
    }
    escape
}
