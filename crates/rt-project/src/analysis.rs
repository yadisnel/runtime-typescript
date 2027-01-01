//! What the compiler finds in a project before it generates code: the problems of its entry points, of its modules
//! and of its types, each at its place.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rtc_diag::{Code, Diagnostic, Origin, Source, Span};
use rtc_hints::habits::{Habits, habits};
use rtc_hints::rewrites::complete;
use rtc_resolve::boundaries::{Boundaries, check as check_boundaries};
use rtc_resolve::entries::{Entries, Entry, EntryKind};
use rtc_resolve::graph::{Graph, GraphDiagnostic, GraphModule, build_with};
use rtc_resolve::hash::interface;
use rtc_resolve::internal::internal;
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::router::{Given, Router, styled_router};
use rtc_resolve::rules::{Context, Root, TargetKind};
use rtc_resolve::scripts::misplaced;
use rtc_resolve::still::StillRoute;
use rtc_sql::records::Records;
use rtc_types::{Checked, File, Library, Linked, QueryRows, SCRIPT, check_queried};

use crate::assets::{self, Assets, Loaded, Making};
use crate::content::{self, Content, Places};
use crate::disk::Once;
use crate::links::WithRoutes;
use crate::pool::Threads;
use crate::project::{Project, ProjectError};
use crate::source_maps::Written;
use crate::templates::RT_ENV;
use crate::text_names::Misfit;
use crate::worker::SiteWorker;
use crate::{
    comptime_calls, durations, hosted, islands, messages, proto_types, request_data, rtx, schedules, sql, text_format,
    text_template, text_types, tsconfig, validated_types, written_routes, zones,
};

/// How long the parts of an analysis took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Times {
    /// The modules, read and parsed.
    pub parsing: Duration,
    /// Their types, and the diagnostics.
    pub types: Duration,
}

/// A project read and checked.
#[derive(Debug)]
pub struct Analysis {
    /// The diagnostics, in no order.
    pub found: Vec<Diagnostic>,
    /// The files they point into: one per module, in the order of the graph, and `tsconfig.json` if there is one.
    pub sources: Vec<Source>,
    /// The modules and their imports.
    pub graph: Graph,
    /// The checked program of the modules that have types.
    pub checked: Checked,
    /// The module of the graph that each file of the checked program is.
    pub typed: Vec<usize>,
    /// How long it took.
    pub times: Times,
    /// The files that the program serves, when it is built.
    pub assets: Assets,
    /// Where the code that the compiler writes for the collections is.
    pub content: Places,
    /// The routes whose pages the build makes.
    pub stills: Vec<StillRoute>,
    /// The service worker of the site, when the files are made.
    pub worker: Option<SiteWorker>,
}

/// The address of the site, for the pages that the build makes.
pub(crate) const SITE: &str = "build.site";

/// Checks the modules the entry points of the project reach; with `paths`, the files of those paths and what they
/// reach, and only the diagnostics of those files. The source files are read through `files`.
///
/// # Errors
///
/// When the manifest of a dependency is wrong, or one of the paths does not exist.
pub fn analyse(
    project: &Project,
    paths: &[PathBuf],
    threads: Threads,
    files: &(dyn SourceProvider + Sync),
) -> Result<Analysis, ProjectError> {
    analyse_with(project, paths, (threads, Making::Types), files)
}

/// The same, with as much of the assets as `making` says.
///
/// # Errors
///
/// Those of [`analyse`].
pub fn analyse_with(
    project: &Project,
    paths: &[PathBuf],
    (threads, making): (Threads, Making<'_>),
    files: &(dyn SourceProvider + Sync),
) -> Result<Analysis, ProjectError> {
    let is_static = matches!(making, Making::Files { is_static: true, .. });
    let context = Context { is_static, ..project.context()? };
    let files = &Once::new(files);
    let mut roots = project.entries(files, &context);
    if !paths.is_empty() {
        roots.entries = chosen(project, files, &roots, paths)?;
    }
    let mut analysis = built(project, &context, &roots, (threads, making), files, Imported::Whole)?;
    if !paths.is_empty() {
        let chosen = &analysis.graph.entries;
        analysis.found.retain(|d| d.primary.as_ref().is_none_or(|p| chosen.contains(&p.span.file)));
    }
    Ok(analysis)
}

/// Checks the script `path`, from the folder of the project, and what it reaches. It may wait at its top level,
/// and the `tsconfig.json` that is next to it is of no interest.
///
/// # Errors
///
/// When the manifest of a dependency is wrong.
pub fn analyse_script(
    project: &Project,
    path: String,
    (threads, making): (Threads, Making<'_>),
    files: &(dyn SourceProvider + Sync),
) -> Result<Analysis, ProjectError> {
    let context = project.context()?;
    let entries = vec![Entry { path, kind: EntryKind::Script, patterns: Vec::new() }];
    let roots = Entries { entries, ..Entries::default() };
    let mut analysis = built(project, &context, &roots, (threads, making), &Once::new(files), Imported::Whole)?;
    analysis.found.retain(|d| d.code != tsconfig::DRIFT);
    Ok(analysis)
}

/// How the modules that are not entry points are checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Imported {
    /// With their bodies.
    Whole,
    /// By their interface, which is all that the entry points see of them.
    Interface,
}

/// Leaves the modules that are not entry points with their interface.
fn leave_interfaces(graph: &mut Graph) {
    let Graph { modules, entries, .. } = graph;
    for (_, module) in modules.iter_mut().enumerate().filter(|(id, _)| !entries.contains(id)) {
        module.program = module.program.as_ref().map(interface);
    }
}

/// What the last check against a database left written of the queries of `project`.
fn records_of(project: &Project) -> Result<Records, ProjectError> {
    Records::read(&project.folder).map_err(|error| ProjectError::Missing(error.to_string()))
}

/// The files of the project among those that have types, whose modules are `typed`.
fn own_files(graph: &Graph, typed: &[usize]) -> Vec<usize> {
    let own = typed.iter().enumerate().filter(|(_, id)| graph.modules[**id].root == Root::Project);
    own.map(|(file, _)| file).collect()
}

/// The router of the routes of `roots`, without one when they have problems, which go to `found`.
fn routed(graph: &Graph, roots: &Entries, given: Given<'_>, found: &mut Vec<Diagnostic>) -> Option<Router> {
    let router = styled_router(graph, roots, given)?;
    // A file that did not parse exports nothing that is known, and it has its own error.
    let known = router.diagnostics.iter().filter(|one| graph.modules[one.index].program.is_some());
    found.extend(known.map(of_graph));
    router.diagnostics.is_empty().then_some(router)
}

/// What is wrong with the entry points, the files that are not code, the imports, and the packages and scripts.
fn of_modules(
    roots: &Entries,
    graph: &Graph,
    [of_assets, of_packages, of_scripts]: [Vec<Diagnostic>; 3],
) -> Vec<Diagnostic> {
    let mut found = of_entries(roots, graph);
    found.extend(of_assets);
    found.extend(graph.diagnostics.iter().map(of_graph));
    found.extend(of_packages);
    found.extend(of_scripts);
    found
}

/// Checks the modules that these entry points reach.
pub(crate) fn built(
    project: &Project,
    context: &Context,
    roots: &Entries,
    (threads, making): (Threads, Making<'_>),
    files: &(dyn SourceProvider + Sync),
    imported: Imported,
) -> Result<Analysis, ProjectError> {
    let start = Instant::now();
    let base_path = project.manifest.text("routing.base_path");
    let files = &WithRoutes::new(files, context, &roots.routes, base_path);
    let written = &Content::new(files, &context.project, &project.manifest);
    let mut graph = build_with(written, context, roots, &threads);
    let places = content::joined(&mut graph, written);
    let parsing = start.elapsed();
    let mut sources: Vec<Source> = graph.modules.iter().map(source).collect();
    let Loaded { mut assets, broken, found: of_assets } =
        assets::load(&mut graph, &mut sources, &project.manifest, (context, files), (making, threads));
    islands::prepare(&mut graph);
    hosted::dress(&mut graph, |id| &mut sources[id].text, &assets, making);
    // The uses of a namespace are in the bodies, which the interface does not have.
    let of_packages = of_packages(&graph, &project.boundaries()?);
    let of_scripts: Vec<Diagnostic> = misplaced(&graph).iter().map(of_graph).collect();
    if imported == Imported::Interface {
        leave_interfaces(&mut graph);
    }
    let mut found = of_modules(roots, &graph, [of_assets, of_packages, of_scripts]);
    let habits = of_project(&graph);
    let styles = assets.styles_of(&graph, making);
    let styles_of = |modules: &[usize]| styles.as_ref()?.of(modules);
    let given = Given { styles: &styles_of, site: project.manifest.text(SITE), is_static: context.is_static };
    let router = routed(&graph, roots, given, &mut found);
    let stills = router.as_ref().map(|router| router.still.clone()).unwrap_or_default();
    let rules = router.as_ref().and_then(|router| router.worker.clone());
    let records = records_of(project)?;
    let (graph, Typed { mut checked, ids: typed, origins }) =
        with_rows(graph, &mut sources, router, (&records, making.library()));
    found.extend(of_checks(&mut checked, (&typed, &sources), &origins, &broken));
    let text_of = |file: usize| Written { name: name(&graph, typed[file]), text: &sources[typed[file]].text };
    let own = own_files(&graph, &typed);
    let browser = islands::browser(&mut checked, (&own, &typed, &text_of), (context, files, &graph), making, project);
    found.extend(browser.misfits.into_iter().map(|misfit| of_misfit(misfit, &typed)));
    assets.outputs.extend(browser.outputs);
    assets.islands = browser.islands;
    let worker = rules.and_then(|rules| islands::worker(rules, &checked.program, (context, files), making, project));
    found = with_habits(found, &habits);
    found.extend(rtx::warnings(&graph, Path::new(&context.toolchain)));
    if let Some((drift, file)) = tsconfig::drift(&project.folder, sources.len()) {
        found.extend(drift);
        sources.push(file);
    }
    let times = Times::default();
    let mut analysis =
        Analysis { found: Vec::new(), sources, graph, checked, typed, times, assets, content: places, stills, worker };
    found.extend(sql::problems(&records, &analysis));
    let found = content::placed(found, written, (&analysis.graph, &mut analysis.content), &mut analysis.sources);
    analysis.found = complete(found, &analysis.sources);
    analysis.times = Times { parsing, types: start.elapsed().saturating_sub(parsing) };
    Ok(analysis)
}

/// The packages of a project and what their imports have against its boundaries, without the types.
#[derive(Debug)]
pub struct Packages {
    /// The problems of the modules and of their imports.
    pub found: Vec<Diagnostic>,
    /// The files they point into, one per module, in the order of the graph.
    pub sources: Vec<Source>,
    /// The modules and their imports.
    pub graph: Graph,
    /// The layers and the rules.
    pub boundaries: Boundaries,
}

/// Checks only the imports of the project (`rt check --boundaries`).
///
/// # Errors
///
/// When a manifest is wrong.
pub fn packages(
    project: &Project,
    threads: Threads,
    files: &(dyn SourceProvider + Sync),
) -> Result<Packages, ProjectError> {
    let (context, boundaries, files) = (project.context()?, project.boundaries()?, &Once::new(files));
    let roots = project.entries(files, &context);
    let seen = &Content::new(files, &context.project, &project.manifest);
    let graph = build_with(seen, &context, &roots, &threads);
    let sources = graph.modules.iter().map(source).collect();
    let mut found = of_packages(&graph, &boundaries);
    found.extend(graph.diagnostics.iter().map(|d| place(d.code, &d.message, (d.index, d.start, d.end), "")));
    Ok(Packages { found, sources, graph, boundaries })
}

/// The imports that cross a boundary, and the uses of what another package keeps for itself.
fn of_packages(graph: &Graph, boundaries: &Boundaries) -> Vec<Diagnostic> {
    let crossed = check_boundaries(graph, boundaries).into_iter().map(|violation| {
        let found = place(violation.code, &violation.message, (violation.index, violation.start, violation.end), "");
        violation.notes.into_iter().fold(found, Diagnostic::note)
    });
    let used = internal(graph).into_iter().map(|d| place(d.code, &d.message, (d.index, d.start, d.end), ""));
    crossed.chain(used).collect()
}

/// The entry points the paths of the command leave: the files they name and the source files of the folders.
pub(crate) fn chosen(
    project: &Project,
    files: &dyn SourceProvider,
    all: &Entries,
    paths: &[PathBuf],
) -> Result<Vec<Entry>, ProjectError> {
    let mut chosen: Vec<Entry> = Vec::new();
    for path in paths {
        let missing = |why: String| ProjectError::Missing(format!("cannot check `{}`: {why}", path.display()));
        // A document of an editor may have no file yet.
        let in_memory = || path.to_str().and_then(|path| files.real_path(path)).map(PathBuf::from);
        let real = path.canonicalize().or_else(|error| in_memory().ok_or_else(|| missing(error.to_string())))?;
        let inside = real.strip_prefix(&project.folder).map_err(|_| missing("it is outside the project".to_owned()))?;
        let mut sources = Vec::new();
        source_files(&real, inside, &mut sources);
        if sources.is_empty() {
            return Err(missing("it has no TypeScript file".to_owned()));
        }
        for file in sources {
            if chosen.iter().any(|entry| entry.path == file) {
                continue;
            }
            let known = all.entries.iter().find(|entry| entry.path == file).cloned();
            // A file that no entry point is becomes one, as a test is: a root that serves no route.
            chosen.push(known.unwrap_or(Entry { path: file, kind: EntryKind::Test, patterns: Vec::new() }));
        }
    }
    Ok(chosen)
}

/// The folders of a project whose files others wrote.
const NOT_SOURCES: [&str; 2] = ["target", "node_modules"];

/// Whether the name of a file is that of a TypeScript one.
pub fn is_typescript(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "ts" || extension == "tsx")
}

/// The TypeScript files at `real`, by their path in the project, sorted; without declarations, hidden files and the
/// folders of [`NOT_SOURCES`].
pub fn source_files(real: &Path, inside: &Path, out: &mut Vec<String>) {
    if real.is_dir() {
        let mut names: Vec<_> =
            std::fs::read_dir(real).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
        names.sort();
        let is_source = |name: &str| !name.starts_with('.') && !NOT_SOURCES.contains(&name);
        for name in names.iter().filter(|name| is_source(&name.to_string_lossy())) {
            source_files(&real.join(name), &inside.join(name), out);
        }
    } else if is_typescript(real) {
        out.extend(inside.to_str().filter(|path| !path.ends_with(".d.ts")).map(str::to_owned));
    }
}

/// A module as a file the diagnostics point into.
fn source(module: &GraphModule) -> Source {
    let origin = match &module.root {
        Root::Project => Origin::Project,
        Root::Std => Origin::Standard(format!("rt:{}", standard_name(&module.path))),
        Root::Dependency(name) => Origin::Dependency(name.clone()),
    };
    Source { path: module.path.clone(), text: readable(&module.source), origin }
}

/// The name an import gives a module of the standard library: `collections/mod.ts` is `collections`.
fn standard_name(path: &str) -> &str {
    path.strip_suffix("/mod.ts").or_else(|| path.strip_suffix(".ts")).unwrap_or(path)
}

/// The text of a file with the offsets of the parser, which count from after a byte order mark: each byte that is not
/// UTF-8 is a `?`.
pub fn readable(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes.utf8_chunks().fold(String::with_capacity(bytes.len()), |mut text, chunk| {
        text.push_str(chunk.valid());
        text.extend(chunk.invalid().iter().map(|_| '?'));
        text
    })
}

/// A diagnostic of the catalogue at some bytes of a file, `(file, start, end)`, with the text under them.
#[must_use]
pub fn place(code: &'static str, message: &str, at: (usize, u32, u32), label: &str) -> Diagnostic {
    let (file, start, end) = at;
    let base = Code::from_name(code).map_or_else(|| Diagnostic::error(code, message), |code| code.diagnostic(message));
    base.at(Span { file, start, end }, label)
}

/// The problems of the entry points, at the start of their files.
fn of_entries(roots: &Entries, graph: &Graph) -> Vec<Diagnostic> {
    let module = |path: &str| graph.entries.iter().copied().find(|id| graph.modules[*id].path == path);
    let placed = |d: &rtc_resolve::entries::Diagnostic| Some(place(d.code, &d.message, (module(&d.file)?, 0, 0), ""));
    roots.diagnostics.iter().filter_map(placed).collect()
}

fn of_graph(d: &GraphDiagnostic) -> Diagnostic {
    place(d.code, &d.message, (d.index, d.start, d.end), "")
}

/// What is wrong in the code of a program. The style sheets of `broken` have errors of their own.
fn of_checks(
    checked: &mut Checked,
    (typed, sources): (&[usize], &[Source]),
    origins: &[rtc_types::Origin],
    broken: &[usize],
) -> Vec<Diagnostic> {
    let classes = assets::classes::misfits(checked, |file| broken.contains(&typed[file]));
    let mut found: Vec<Diagnostic> = classes.into_iter().map(|misfit| of_misfit(misfit, typed)).collect();
    found.extend(of_types(checked, typed));
    found.extend(of_calls(checked, (typed, sources), origins));
    found
}

/// The type errors and the strict rules.
fn of_types(checked: &Checked, typed: &[usize]) -> Vec<Diagnostic> {
    let found = checked.diagnostics.iter();
    found.map(|d| place(d.code, &message(d), (typed[d.file], d.start, d.end), &d.label)).collect()
}

/// The templates of `format` and of `Template` that their calls do not fit, the calls of `comptime` that are wrong, the types
/// without a validator, those of the paths and the queries that no text gives, the cached
/// functions that read the request, the texts that are no duration, no cron schedule or no time zone, and the routes that
/// are written wrong.
fn of_calls(
    checked: &mut Checked,
    (typed, sources): (&[usize], &[Source]),
    origins: &[rtc_types::Origin],
) -> Vec<Diagnostic> {
    let text_of = |file: usize| Some(sources[*typed.get(file)?].text.as_str());
    let of_format = text_format::misfits(checked);
    let found = [
        text_template::misfits(checked),
        comptime_calls::misfits(checked, &text_of),
        validated_types::misfits(checked),
        proto_types::misfits(checked, &text_of),
        text_types::misfits(checked, origins),
        durations::misfits(checked),
        request_data::misfits(checked),
        schedules::misfits(checked),
        zones::misfits(checked),
        messages::misfits(checked),
        written_routes::misfits(checked),
    ];
    of_format.into_iter().chain(found.into_iter().flatten()).map(|misfit| of_misfit(misfit, typed)).collect()
}

fn of_misfit(misfit: Misfit, typed: &[usize]) -> Diagnostic {
    let at = Span { file: typed[misfit.file], start: misfit.at.start, end: misfit.at.end };
    misfit.code.diagnostic(misfit.message).at(at, "")
}

/// The habits of each source module of the project, with the module they are in.
fn of_project(graph: &Graph) -> Vec<(usize, Habits)> {
    let modules = graph.modules.iter().enumerate();
    let own = modules.filter(|(_, module)| module.root == Root::Project && module.kind == TargetKind::Source);
    own.filter_map(|(id, module)| Some((id, habits(module.program.as_ref()?)))).collect()
}

/// The diagnostics with those of the habits, which take the place of the ones they explain.
fn with_habits(found: Vec<Diagnostic>, habits: &[(usize, Habits)]) -> Vec<Diagnostic> {
    let explained: HashSet<Span> = habits
        .iter()
        .flat_map(|(file, habits)| habits.explained.iter().map(|at| Span { file: *file, start: at.start, end: at.end }))
        .collect();
    let own = habits.iter().flat_map(|(file, habits)| {
        habits.found.iter().map(|habit| {
            let at = Span { file: *file, start: habit.at.start, end: habit.at.end };
            habit.code.diagnostic(habit.message()).at(at, "")
        })
    });
    let others = found.into_iter().filter(|d| d.primary.as_ref().is_none_or(|p| !explained.contains(&p.span)));
    others.chain(own).collect()
}

/// The modules of a graph with their types.
struct Typed {
    checked: Checked,
    /// The module that each file of the program is.
    ids: Vec<usize>,
    /// What the router calls.
    origins: Vec<rtc_types::Origin>,
}

/// Checks the types of a program. The queries that write no type for their rows take that of their records, and which
/// ones they are is known once the program has types, so a program with such a query is checked twice.
fn with_rows(
    mut graph: Graph,
    sources: &mut Vec<Source>,
    router: Option<Router>,
    (records, library): (&Records, Option<&Library>),
) -> (Graph, Typed) {
    if records.is_empty() {
        let typed = check(&mut graph, sources, router, (&QueryRows::new(), library));
        return (graph, typed);
    }
    let before: Vec<_> = graph.modules.iter().map(|module| module.program.clone()).collect();
    let Typed { checked, ids, origins } = check(&mut graph, sources, router.clone(), (&QueryRows::new(), library));
    let analysis = Analysis {
        found: Vec::new(),
        sources: std::mem::take(sources),
        graph,
        checked,
        typed: ids,
        times: Times::default(),
        assets: Assets::default(),
        content: Places::default(),
        stills: Vec::new(),
        worker: None,
    };
    let rows = sql::rows(records, &analysis);
    let Analysis { sources: read, mut graph, checked, typed: ids, .. } = analysis;
    *sources = read;
    if rows.is_empty() {
        return (graph, Typed { checked, ids, origins });
    }
    for (module, program) in graph.modules.iter_mut().zip(before) {
        module.program = program;
    }
    let typed = check(&mut graph, sources, router, (&rows, library));
    (graph, typed)
}

/// Checks the modules the graph has parsed, with the types of the rows of the queries that write none.
fn check(
    graph: &mut Graph,
    sources: &[Source],
    router: Option<Router>,
    (rows, library): (&QueryRows, Option<&Library>),
) -> Typed {
    let typed = |module: &GraphModule| {
        matches!(module.kind, TargetKind::Source | TargetKind::Declaration) || module.program.is_some()
    };
    let ids: Vec<usize> = (0..graph.modules.len()).filter(|id| typed(&graph.modules[*id])).collect();
    let place: HashMap<usize, usize> = ids.iter().enumerate().map(|(place, id)| (*id, place)).collect();
    let names: Vec<String> = ids.iter().map(|id| checker_name(graph, *id)).collect();
    // The files of `std/` that the types of the rows name.
    let is_named = |id: &&usize| !rows.is_empty() && graph.modules[**id].root == Root::Std;
    let of_rows: Vec<(String, usize)> =
        ids.iter().filter(is_named).map(|id| (format!("rt:{}", graph.modules[*id].path), place[id])).collect();
    let program: Vec<Linked<'_>> = ids
        .iter()
        .zip(&names)
        .map(|(id, name)| {
            let module = &mut graph.modules[*id];
            let to = |edge: &rtc_resolve::graph::Edge| Some((edge.specifier.clone(), *place.get(&edge.target?)?));
            let imports = of_rows.iter().cloned().chain(module.imports.iter().filter_map(to)).collect();
            Linked { file: File { name, text: &sources[*id].text }, module: module.program.take(), imports }
        })
        .collect();
    let router = router.map(|router| typed_router(router, &place));
    let order = graph.order.iter().filter_map(|id| place.get(id).copied()).collect();
    let mut checked = check_queried(program, RT_ENV, router.as_ref(), rows, order, library);
    // What comes after the checker says where a module is in the project.
    // The module of the error classes, which the checker adds after them, has its own name.
    for module in &mut checked.program.modules {
        if let Some(id) = ids.get(module.file) {
            module.name = name(graph, *id);
        }
    }
    Typed { checked, ids, origins: router.map(|router| router.origins).unwrap_or_default() }
}

/// The router for the checker, where `place` says which module of the program each one of the graph is.
fn typed_router(router: Router, place: &HashMap<usize, usize>) -> rtc_types::Router {
    let Router { text, modules, origins, .. } = router;
    let origin = |origin: rtc_resolve::router::Origin| rtc_types::Origin {
        call: origin.call,
        code: origin.code,
        what: origin.what,
        file: place[&origin.module],
        start: origin.start,
        end: origin.end,
        parameters: origin.parameters,
    };
    let modules = modules.into_iter().map(|(specifier, module)| (specifier, place[&module])).collect();
    rtc_types::Router { text, modules, origins: origins.into_iter().map(origin).collect() }
}

/// The message of a type error, with the number of the official compiler when no code of rt stands for it.
fn message(d: &rtc_types::Diagnostic) -> String {
    if d.code == Code::TypeOther.name() { format!("{} (TS{})", d.message, d.official) } else { d.message.clone() }
}

/// The name of a module for the type checker: that of a module of the project is its path from `src`, by which the
/// checker knows `src/main.ts`.
fn checker_name(graph: &Graph, id: usize) -> String {
    let module = &graph.modules[id];
    match &module.root {
        Root::Project if is_of_library(graph, id) => name(graph, id),
        Root::Project if module.entry == Some(EntryKind::Script) => format!("{SCRIPT}{}", module.path),
        Root::Project => module.path.strip_prefix("src/").map_or_else(|| format!("../{}", module.path), str::to_owned),
        Root::Std | Root::Dependency(_) => name(graph, id),
    }
}

/// Whether the module `id` is one that the library gives to the programs. The library is a project too, and what the
/// commands write in its hidden folder is a program that uses it.
fn is_of_library(graph: &Graph, id: usize) -> bool {
    let module = &graph.modules[id];
    let is_own = graph.is_library && module.root == Root::Project && !module.path.starts_with('.');
    module.root == Root::Std || is_own
}

/// The name of the module `id` of the graph.
fn name(graph: &Graph, id: usize) -> String {
    let module = &graph.modules[id];
    match &module.root {
        _ if is_of_library(graph, id) => format!("rt:{}", module.path),
        Root::Project | Root::Std => module.path.clone(),
        Root::Dependency(name) => format!("{name}/{}", module.path),
    }
}

impl Analysis {
    /// The names of the files of the checked program.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.typed.iter().map(|id| name(&self.graph, *id)).collect()
    }

    /// The files of the checked program, with the names of [`names`](Self::names).
    #[must_use]
    pub fn files<'a>(&'a self, names: &'a [String]) -> Vec<File<'a>> {
        names.iter().zip(&self.typed).map(|(name, id)| File { name, text: &self.sources[*id].text }).collect()
    }

    /// The graph as `rt check --graph` prints it: the modules in the order they initialize, each with its imports, then
    /// those that only give types.
    #[must_use]
    pub fn graph_text(&self) -> String {
        let modules = &self.graph.modules;
        let mut out = String::new();
        let typed = (0..modules.len()).filter(|id| !self.graph.order.contains(id));
        for id in self.graph.order.iter().copied().chain(typed) {
            let entry = match (modules[id].entry, self.graph.order.contains(&id)) {
                (Some(_), _) => " (entry)",
                (None, true) => "",
                (None, false) => " (types only)",
            };
            let _ = writeln!(out, "{}{entry}", name(&self.graph, id));
            for edge in &modules[id].imports {
                let target = edge.target.map_or("not found".to_owned(), |target| name(&self.graph, target));
                let _ = writeln!(out, "  {} -> {target}", edge.specifier);
            }
        }
        out
    }
}
