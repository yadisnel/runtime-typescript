//! The module graph (006 FR-012, FR-013): the modules reachable from the entry points, parsed, their imports
//! resolved, the order in which they initialize (ECMAScript's post-order over value imports), the import cycles, the
//! server-only modules and the reads of `module::tdz-certain`.

use std::collections::{BTreeMap, HashMap, VecDeque};

use rtc_swc::ast::{ImportSpecifier, Module, ModuleDecl, ModuleItem};
use rtc_swc::common::BytePos;
use rtc_syntax::imports::{ImportKind, imports};
use rtc_syntax::parse::{FileKind, Parsed, parse_file};

use crate::codes;
use crate::entries::{Entries, EntryKind};
use crate::provider::SourceProvider;
use crate::rules::{Context, ModuleRef, Root, TargetKind, resolve, root_folder};
use crate::tdz::{Binding, exported_bindings, name, top_level_reads};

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

/// A problem of the graph, in a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphDiagnostic {
    /// Its code.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// The module's path from its root.
    pub module: String,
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

/// Builds the graph of the project from its entry points. The caller's thread must have the parser's stack.
#[must_use]
pub fn build(provider: &dyn SourceProvider, context: &Context, found: &Entries) -> Graph {
    let mut graph = Graph::default();
    let mut ids: HashMap<(Root, String), usize> = HashMap::new();
    let mut queue = VecDeque::new();
    for entry in &found.entries {
        let id = add(&mut graph, &mut ids, Root::Project, entry.path.clone(), TargetKind::Source, &mut queue);
        graph.modules[id].entry = Some(entry.kind);
        graph.entries.push(id);
    }
    while let Some(id) = queue.pop_front() {
        load(provider, context, &mut graph, &mut ids, id, &mut queue);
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

/// Reads, parses and resolves one module.
fn load(
    provider: &dyn SourceProvider,
    context: &Context,
    graph: &mut Graph,
    ids: &mut HashMap<(Root, String), usize>,
    id: usize,
    queue: &mut VecDeque<usize>,
) {
    let (root, path, kind) = {
        let m = &graph.modules[id];
        (m.root.clone(), m.path.clone(), m.kind)
    };
    let folder = root_folder(context, &root).unwrap_or_default();
    let source = provider.read(&format!("{folder}/{path}")).unwrap_or_default();
    let parsed = parse(kind, &path, &source);
    let mut edges = Vec::new();
    if let Some(Parsed { program, diagnostics, .. }) = parsed {
        for d in diagnostics {
            let diagnostic =
                GraphDiagnostic { code: d.code, message: d.message, module: path.clone(), start: d.start, end: d.end };
            graph.diagnostics.push(diagnostic);
        }
        let from = ModuleRef { root: root.clone(), path: path.clone() };
        for import in program.as_ref().map(imports).unwrap_or_default() {
            let target = match resolve(provider, context, &from, &import.specifier, import.json) {
                Ok(t) => Some(add(graph, ids, t.root, t.path, t.kind, queue)),
                Err(e) => {
                    let (start, end) = (import.start, import.end);
                    graph.diagnostics.push(GraphDiagnostic {
                        code: e.code,
                        message: e.message,
                        module: path.clone(),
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
        graph.modules[id].program = program;
    }
    graph.modules[id].source = source;
    graph.modules[id].imports = edges;
}

/// The parse of a module by its kind; an asset has none.
fn parse(kind: TargetKind, path: &str, source: &[u8]) -> Option<Parsed> {
    match kind {
        TargetKind::Asset => None,
        TargetKind::Json => Some(rtc_syntax::json::parse_json_module(source)),
        TargetKind::Declaration => Some(parse_file(source, FileKind::Dts)),
        TargetKind::Source => {
            let tsx = rtc_syntax::ext::classify(path) == rtc_syntax::ext::ModuleKind::Source(FileKind::Tsx);
            Some(parse_file(source, if tsx { FileKind::Tsx } else { FileKind::Ts }))
        }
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

/// What a local import binding names: the import it comes from and the exported name, or `None` for a namespace.
type LocalImports = BTreeMap<String, (usize, Option<String>)>;

/// The local names of a module's import declarations.
fn local_imports(program: &Module) -> LocalImports {
    let mut locals = BTreeMap::new();
    let mut index = 0;
    for item in &program.body {
        let ModuleItem::ModuleDecl(decl) = item else { continue };
        match decl {
            ModuleDecl::Import(import) => {
                for spec in &import.specifiers {
                    let (local, imported) = match spec {
                        ImportSpecifier::Named(named) => {
                            let imported =
                                Some(named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), name));
                            (named.local.sym.to_string(), imported)
                        }
                        ImportSpecifier::Default(default) => {
                            (default.local.sym.to_string(), Some("default".to_owned()))
                        }
                        ImportSpecifier::Namespace(ns) => (ns.local.sym.to_string(), None),
                    };
                    locals.insert(local, (index, imported));
                }
                index += 1;
            }
            ModuleDecl::ExportAll(_) => index += 1,
            ModuleDecl::ExportNamed(named) if named.src.is_some() => index += 1,
            _ => {}
        }
    }
    locals
}

/// The certain reads of a binding before the module that declares it has run (FR-013).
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
            let Some(target) = module.imports.get(*import).and_then(|e| e.target) else { continue };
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
                    start: read.start,
                    end: read.end,
                });
            }
        }
    }
    found
}

/// The imports of server-only modules that client code reaches (FR-012): from the island modules through value
/// imports, every import of a `*.server.ts` module that `allowed` does not accept (044 accepts its queries, actions and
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
                    start: edge.start,
                    end: edge.end,
                });
            }
        }
    }
    found
}
