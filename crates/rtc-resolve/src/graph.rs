//! The module graph: the modules reachable from the entry points, parsed, their imports
//! resolved, the order in which they initialize (ECMAScript's post-order over value imports), the import cycles, the
//! server-only modules and the reads of `module::tdz-certain`.

use std::collections::{BTreeMap, HashMap, VecDeque};

use rtc_swc::ast::{Decl, Expr, ImportSpecifier, Lit, Module, ModuleDecl, ModuleItem, Pat};
use rtc_swc::common::BytePos;
use rtc_syntax::imports::{Import, ImportKind, imports};
use rtc_syntax::parse::{FileKind, Parsed, parse_file};

use crate::assets;
use crate::codes;
use crate::entries::{Entries, EntryKind, is_social_image, site_file};
use crate::provider::SourceProvider;
use crate::rules::{Context, ModuleRef, ResolveError, Root, Target, TargetKind, resolve, root_folder};
use crate::still;
use crate::tdz::{Binding, exported_bindings, name, top_level_reads};
use crate::worker;

/// An import of a module in the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The specifier.
    pub specifier: String,
    /// The first byte of its string literal.
    pub start: u32,
    /// The byte after it.
    pub end: u32,
    /// Value or type.
    pub kind: ImportKind,
    /// The module it leads to, when it resolved.
    pub target: Option<usize>,
}

/// A module of the graph.
#[derive(Clone, Debug)]
pub struct GraphModule {
    /// Its root.
    pub root: Root,
    /// Its canonical path from the root.
    pub path: String,
    /// What it is.
    pub kind: TargetKind,
    /// Its entry kind, for an entry point.
    pub entry: Option<EntryKind>,
    /// Whether it is a `*.server.ts` module, which never reaches client code.
    pub server_only: bool,
    /// Its bytes.
    pub source: Vec<u8>,
    /// Its syntax tree, when it parsed.
    pub program: Option<Module>,
    /// Its imports, in file order.
    pub imports: Vec<Edge>,
}

impl GraphModule {
    /// The module that the import whose specifier starts at a byte leads to.
    pub(crate) fn target_at(&self, start: u32) -> Option<usize> {
        self.imports.iter().find(|edge| edge.start == start)?.target
    }

    /// Its text, with the offsets of the parser, which count from after a byte order mark; empty when it is not UTF-8.
    #[must_use]
    pub fn text(&self) -> &str {
        let bytes = self.source.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&self.source);
        std::str::from_utf8(bytes).unwrap_or_default()
    }
}

/// A problem of the graph, in a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphDiagnostic {
    /// Its code.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// The module's path from its root.
    pub module: String,
    /// The module's index in [`Graph::modules`].
    pub index: usize,
    /// The first byte.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
}

/// The module graph of a program.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    /// Every reachable module.
    pub modules: Vec<GraphModule>,
    /// The entry points, by module.
    pub entries: Vec<usize>,
    /// The order in which the modules that run initialize.
    pub order: Vec<usize>,
    /// Groups of modules that import each other through value imports.
    pub cycles: Vec<Vec<usize>>,
    /// Problems found.
    pub diagnostics: Vec<GraphDiagnostic>,
}

/// The byte offset of an SWC position.
pub(crate) fn offset(pos: BytePos) -> u32 {
    pos.0.saturating_sub(1)
}

/// What loading one module gives, before it joins the graph: its bytes, its tree, its syntax diagnostics and each
/// import with its resolution.
pub struct Loaded {
    source: Vec<u8>,
    program: Option<Module>,
    diagnostics: Vec<rtc_syntax::parse::Diagnostic>,
    imports: Vec<(Import, Result<Target, ResolveError>)>,
}

/// One module to load.
pub type Job<'a> = Box<dyn FnOnce() -> Loaded + Send + 'a>;

/// Runs the loading of a frontier of modules and gives the results in the order of the jobs. The driver runs
/// them on threads with the parser's stack, one per host core; [`Serial`] runs them in order on the caller's thread,
/// whose stack must then be the parser's.
pub trait Pool<'a> {
    /// The results of `jobs`, in their order.
    fn run(&self, jobs: Vec<Job<'a>>) -> Vec<Loaded>;
}

/// A pool that runs every job on the caller's thread, in order.
pub struct Serial;

impl<'a> Pool<'a> for Serial {
    fn run(&self, jobs: Vec<Job<'a>>) -> Vec<Loaded> {
        jobs.into_iter().map(|job| job()).collect()
    }
}

/// Builds the graph of the project from its entry points on the caller's thread, whose stack must be the parser's.
#[must_use]
pub fn build(provider: &(dyn SourceProvider + Sync), context: &Context, found: &Entries) -> Graph {
    build_with(provider, context, found, &Serial)
}

/// Builds the graph, loading each frontier of new modules through `pool`. The graph is the same whatever the pool:
/// modules get their ids in the order of the frontier and of their imports.
#[must_use]
pub fn build_with<'a>(
    provider: &'a (dyn SourceProvider + Sync),
    context: &'a Context,
    found: &Entries,
    pool: &dyn Pool<'a>,
) -> Graph {
    let mut graph = Graph::default();
    let mut ids: HashMap<(Root, String), usize> = HashMap::new();
    let mut queue = VecDeque::new();
    for entry in &found.entries {
        let kind = if entry.kind == EntryKind::Icon { TargetKind::Asset } else { TargetKind::Source };
        let id = add(&mut graph, &mut ids, Root::Project, entry.path.clone(), kind, &mut queue);
        graph.modules[id].entry = Some(entry.kind);
        graph.entries.push(id);
    }
    while !queue.is_empty() {
        let frontier: Vec<usize> = queue.drain(..).collect();
        let jobs: Vec<Job<'a>> = frontier
            .iter()
            .map(|&id| {
                let m = &graph.modules[id];
                let (root, path, kind) = (m.root.clone(), m.path.clone(), m.kind);
                Box::new(move || load(provider, context, root, path, kind)) as Job<'a>
            })
            .collect();
        for (id, loaded) in frontier.into_iter().zip(pool.run(jobs)) {
            join(&mut graph, &mut ids, id, loaded, &mut queue);
        }
    }
    graph.order = post_order(&graph);
    graph.cycles = cycles(&graph);
    let tdz = tdz_reads(&graph);
    graph.diagnostics.extend(tdz);
    graph
}

/// The id of a module, added and queued if new.
fn add(
    graph: &mut Graph,
    ids: &mut HashMap<(Root, String), usize>,
    root: Root,
    path: String,
    kind: TargetKind,
    queue: &mut VecDeque<usize>,
) -> usize {
    *ids.entry((root.clone(), path.clone())).or_insert_with(|| {
        let server_only = path.ends_with(".server.ts");
        let module = GraphModule {
            root,
            path,
            kind,
            entry: None,
            server_only,
            source: Vec::new(),
            program: None,
            imports: Vec::new(),
        };
        graph.modules.push(module);
        queue.push_back(graph.modules.len() - 1);
        graph.modules.len() - 1
    })
}

/// The module with the types of JSX and what its elements call, which a module with elements imports without a word. In a
/// toolchain without it, nobody is told of an import that is not written.
const JSX_RUNTIME: &str = "rt:ui/jsx-runtime";

/// The module that renders the pages of `src/routes/`, which only the router imports.
const PAGES: &str = "rt:ui/page";
/// The one that has the pages of the build.
const STILL: &str = "rt:ui/still";
/// The one that has their shells.
const SHELL: &str = "rt:ui/shell";
/// The one that answers for `sitemap.ts`, `robots.ts` and `manifest.ts`, which only the router imports too.
const SITE_FILES: &str = "rt:http/site_files";
/// The one that answers with the images of `opengraph-image.tsx`.
const SOCIAL_IMAGES: &str = "rt:ui/social_route";

const MAIN: &str = "src/main.ts";
const ROUTES: &str = "src/routes/";

/// Whether the module of the project at `path` may be part of an application: a route, or a `src/main.ts` with a default
/// export.
fn is_of_an_application(path: &str, program: &Module) -> bool {
    let is_default = |item: &ModuleItem| {
        let ModuleItem::ModuleDecl(decl) = item else { return false };
        matches!(decl, ModuleDecl::ExportDefaultExpr(_) | ModuleDecl::ExportDefaultDecl(_))
    };
    path.starts_with(ROUTES) || (path == MAIN && program.body.iter().any(is_default))
}

fn is_tsx(path: &str) -> bool {
    rtc_syntax::ext::classify(path) == rtc_syntax::ext::ModuleKind::Source(FileKind::Tsx)
}

/// Whether the module at `path` may have elements of JSX, whose tags all have one of these texts.
fn has_elements(path: &str, source: &[u8]) -> bool {
    is_tsx(path) && source.windows(2).any(|pair| pair == b"</" || pair == b"/>")
}

/// The modules that the router needs for what the page `program` asks of the build, by what it declares.
fn of_the_build(program: &Module) -> Vec<&'static str> {
    let declared = program.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
            Decl::Var(var) => Some(var),
            _ => None,
        },
        _ => None,
    });
    let mut modules = Vec::new();
    for one in declared.flat_map(|var| &var.decls) {
        let Pat::Ident(name) = &one.name else { continue };
        let name = name.id.sym.as_str();
        if [still::PRERENDER, still::REVALIDATE].contains(&name) {
            modules.push(STILL);
        }
        if name == worker::NAME {
            modules.push(worker::MODULE);
        }
        let is_partial =
            matches!(one.init.as_deref(), Some(Expr::Lit(Lit::Str(text))) if text.value == *still::PARTIAL);
        if name == still::PRERENDER && is_partial {
            modules.push(SHELL);
        }
    }
    modules.sort_unstable();
    modules.dedup();
    modules
}

/// Reads, parses and resolves one module; it touches nothing shared, so modules load in parallel.
fn load(
    provider: &(dyn SourceProvider + Sync),
    context: &Context,
    root: Root,
    path: String,
    kind: TargetKind,
) -> Loaded {
    let folder = root_folder(context, &root).unwrap_or_default();
    let source = provider.read(&format!("{folder}/{path}")).unwrap_or_default();
    let Some(Parsed { mut program, mut diagnostics, .. }) = parse(kind, &path, &source) else {
        return Loaded { source, program: None, diagnostics: Vec::new(), imports: Vec::new() };
    };
    let (wrong, named) = program.as_mut().map(|program| assets::imported(program, &source)).unwrap_or_default();
    diagnostics.extend(wrong);
    let serves = !context.of_application.is_empty()
        && root == Root::Project
        && program.as_ref().is_some_and(|program| is_of_an_application(&path, program));
    let is_page = root == Root::Project && path.starts_with(ROUTES) && is_tsx(&path);
    let runtime = (is_page || has_elements(&path, &source)).then_some(JSX_RUNTIME);
    let is_site_file = root == Root::Project && site_file(&path).is_some();
    let of_router = is_page.then_some(PAGES).or_else(|| is_site_file.then_some(SITE_FILES));
    let of_image = (is_page && is_social_image(&path)).then_some(SOCIAL_IMAGES);
    let of_exports = program.as_ref().filter(|_| is_page).map(of_the_build).unwrap_or_default();
    let of_build = if context.is_static && (is_page || is_site_file) {
        let others = of_exports.into_iter().filter(|module| *module == worker::MODULE);
        others.chain([STILL]).collect()
    } else {
        of_exports
    };
    let of_elements = runtime.into_iter().chain(of_router).chain(of_build).chain(of_image);
    let of_application = context.of_application.iter().copied().filter(|_| serves);
    let unwritten = |specifier: &str| Import {
        specifier: specifier.to_owned(),
        start: 0,
        end: 0,
        kind: ImportKind::Value,
        json: false,
    };
    let from = ModuleRef { root, path };
    let written = program.as_ref().map(imports).unwrap_or_default();
    let resolved = |import: Import| {
        let place = (&from.root, folder.as_str());
        let of_call = named.contains(&import.start).then(|| assets::resolved(provider, place, &import.specifier));
        let target =
            of_call.flatten().unwrap_or_else(|| resolve(provider, context, &from, &import.specifier, import.json));
        (import, target)
    };
    let of_elements = of_elements.map(unwritten).map(resolved).filter(|(_, target)| target.is_ok());
    // What the settings ask for is there, or the program would run without it and nobody would know.
    let needed = of_application.map(unwritten).chain(written).map(resolved);
    let imports = of_elements.chain(needed).collect();
    Loaded { source, program, diagnostics, imports }
}

/// Adds a loaded module to the graph: its diagnostics, its edges, and the new modules it imports to the queue.
fn join(
    graph: &mut Graph,
    ids: &mut HashMap<(Root, String), usize>,
    id: usize,
    loaded: Loaded,
    queue: &mut VecDeque<usize>,
) {
    let path = graph.modules[id].path.clone();
    let placed = |d: rtc_syntax::parse::Diagnostic| GraphDiagnostic {
        code: d.code,
        message: d.message,
        module: path.clone(),
        index: id,
        start: d.start,
        end: d.end,
    };
    graph.diagnostics.extend(loaded.diagnostics.into_iter().map(placed));
    let mut edges = Vec::new();
    for (import, target) in loaded.imports {
        let target = match target {
            Ok(t) => Some(add(graph, ids, t.root, t.path, t.kind, queue)),
            Err(e) => {
                let (start, end) = (import.start, import.end);
                graph.diagnostics.push(GraphDiagnostic {
                    code: e.code,
                    message: e.message,
                    module: path.clone(),
                    index: id,
                    start,
                    end,
                });
                None
            }
        };
        edges.push(Edge {
            specifier: import.specifier,
            start: import.start,
            end: import.end,
            kind: import.kind,
            target,
        });
    }
    let module = &mut graph.modules[id];
    module.source = loaded.source;
    module.program = loaded.program;
    module.imports = edges;
}

/// The parse of a module by its kind; an asset has none.
fn parse(kind: TargetKind, path: &str, source: &[u8]) -> Option<Parsed> {
    match kind {
        TargetKind::Asset => None,
        TargetKind::Json => Some(rtc_syntax::json::parse_json_module(source)),
        TargetKind::Declaration => Some(parse_file(source, FileKind::Dts)),
        TargetKind::Source => Some(parse_file(source, if is_tsx(path) { FileKind::Tsx } else { FileKind::Ts })),
    }
}

/// The value imports of a module that resolved.
fn value_targets(module: &GraphModule) -> impl Iterator<Item = usize> + '_ {
    module.imports.iter().filter(|e| e.kind == ImportKind::Value).filter_map(|e| e.target)
}

/// ECMAScript's order: depth first from each entry point, a module after the modules it imports.
fn post_order(graph: &Graph) -> Vec<usize> {
    let mut seen = vec![false; graph.modules.len()];
    let mut order = Vec::new();
    for &entry in &graph.entries {
        if seen[entry] {
            continue;
        }
        seen[entry] = true;
        let mut stack = vec![(entry, value_targets(&graph.modules[entry]).collect::<Vec<_>>().into_iter())];
        while let Some((id, next)) = stack.last_mut() {
            if let Some(child) = next.find(|t| !seen[*t]) {
                seen[child] = true;
                stack.push((child, value_targets(&graph.modules[child]).collect::<Vec<_>>().into_iter()));
            } else {
                order.push(*id);
                stack.pop();
            }
        }
    }
    order
}

/// The groups of modules that import each other (Tarjan's strongly connected components over value imports).
fn cycles(graph: &Graph) -> Vec<Vec<usize>> {
    let n = graph.modules.len();
    let (mut index, mut low, mut on) = (vec![usize::MAX; n], vec![0; n], vec![false; n]);
    let (mut next, mut stack, mut found) = (0, Vec::new(), Vec::new());
    for start in 0..n {
        if index[start] != usize::MAX {
            continue;
        }
        let mut work = vec![(start, value_targets(&graph.modules[start]).collect::<Vec<_>>().into_iter())];
        index[start] = next;
        low[start] = next;
        next += 1;
        stack.push(start);
        on[start] = true;
        while let Some((v, children)) = work.last_mut() {
            let v = *v;
            if let Some(w) = children.next() {
                if index[w] == usize::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on[w] = true;
                    work.push((w, value_targets(&graph.modules[w]).collect::<Vec<_>>().into_iter()));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            work.pop();
            if let Some((parent, _)) = work.last() {
                low[*parent] = low[*parent].min(low[v]);
            }
            if low[v] == index[v] {
                let mut group = Vec::new();
                while let Some(w) = stack.pop() {
                    on[w] = false;
                    group.push(w);
                    if w == v {
                        break;
                    }
                }
                let looped = value_targets(&graph.modules[v]).any(|t| t == v);
                if group.len() > 1 || looped {
                    group.sort_unstable();
                    found.push(group);
                }
            }
        }
    }
    found
}

/// What a local import binding names: where the specifier of its import starts, and the exported name, or `None` for a
/// namespace.
pub(crate) type LocalImports = BTreeMap<String, (u32, Option<String>)>;

/// The local names of a module's import declarations.
pub(crate) fn local_imports(program: &Module) -> LocalImports {
    let mut locals = BTreeMap::new();
    for item in &program.body {
        let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item else { continue };
        for spec in &import.specifiers {
            let (local, imported) = match spec {
                ImportSpecifier::Named(named) => {
                    let imported = Some(named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), name));
                    (named.local.sym.to_string(), imported)
                }
                ImportSpecifier::Default(default) => (default.local.sym.to_string(), Some("default".to_owned())),
                ImportSpecifier::Namespace(ns) => (ns.local.sym.to_string(), None),
            };
            locals.insert(local, (offset(import.src.span.lo), imported));
        }
    }
    locals
}

/// The certain reads of a binding before the module that declares it has run.
fn tdz_reads(graph: &Graph) -> Vec<GraphDiagnostic> {
    let mut position = vec![usize::MAX; graph.modules.len()];
    for (i, &id) in graph.order.iter().enumerate() {
        position[id] = i;
    }
    let mut found = Vec::new();
    for &id in &graph.order {
        let module = &graph.modules[id];
        let Some(program) = &module.program else { continue };
        let locals = local_imports(program);
        for read in top_level_reads(program) {
            let Some((import, imported)) = locals.get(&read.local) else { continue };
            let Some(target) = module.target_at(*import) else { continue };
            let Some(exported) = imported.clone().or_else(|| read.member.clone()) else { continue };
            let later = target != id && position[target] != usize::MAX && position[target] > position[id];
            let declares = graph.modules[target].program.as_ref().map(exported_bindings);
            if later && declares.and_then(|b| b.get(&exported).copied()) == Some(Binding::Tdz) {
                let other = &graph.modules[target].path;
                let through = if imported.is_none() { format!(" (through `{}`)", read.local) } else { String::new() };
                let message = format!(
                    "`{exported}`{through} is read at the top level of {} before {other}, which declares it, has run: their import cycle runs {} first",
                    module.path, module.path
                );
                found.push(GraphDiagnostic {
                    code: codes::TDZ_CERTAIN,
                    message,
                    module: module.path.clone(),
                    index: id,
                    start: read.start,
                    end: read.end,
                });
            }
        }
    }
    found
}

/// The imports of server-only modules that client code reaches: from the island modules through value
/// imports, every import of a `*.server.ts` module that `allowed` does not accept (`allowed` accepts its queries, actions and
/// streams) is `module::server-in-client`.
pub fn server_in_client(
    graph: &Graph,
    islands: &[usize],
    allowed: &dyn Fn(&GraphModule, &Edge) -> bool,
) -> Vec<GraphDiagnostic> {
    let mut seen = vec![false; graph.modules.len()];
    let mut queue: VecDeque<usize> = islands.iter().copied().collect();
    let mut found = Vec::new();
    while let Some(id) = queue.pop_front() {
        if std::mem::replace(&mut seen[id], true) {
            continue;
        }
        let module = &graph.modules[id];
        for edge in module.imports.iter().filter(|e| e.kind == ImportKind::Value) {
            let Some(target) = edge.target else { continue };
            if !graph.modules[target].server_only {
                queue.push_back(target);
            } else if !allowed(module, edge) {
                let message = format!(
                    "{} imports {}, which runs only on the server, into code that reaches the browser",
                    module.path, graph.modules[target].path
                );
                found.push(GraphDiagnostic {
                    code: codes::SERVER_IN_CLIENT,
                    message,
                    module: module.path.clone(),
                    index: id,
                    start: edge.start,
                    end: edge.end,
                });
            }
        }
    }
    found
}
