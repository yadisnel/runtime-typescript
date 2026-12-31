//! The router of a project (`contracts/router.md`): the text of the module that calls the functions that the files of
//! `src/routes/` export with the name of a method, inside the middleware of their folders.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;

use rtc_swc::ast::{Decl, ExportSpecifier, ModuleDecl, ModuleItem, ObjectPatProp, Pat};
use rtc_swc::common::{Span, Spanned as _};

use crate::codes;
use crate::covers::{Kind, around, covers, layouts_of};
use crate::entries::{Entries, EntryKind, site_file, text_of};
use crate::graph::{Graph, GraphDiagnostic, GraphModule, offset};
use crate::intercepts::Intercept;
use crate::pages::{self, Call, Page};
use crate::refusals::Refusals;
use crate::route_tree::{Node, Tree};
use crate::routes::{Route, is_same};
use crate::scopes::{Scopes, Step};
use crate::slots::{Slot, Slots, marks};
use crate::still::{self, Still, StillRoute};
use crate::still_site;
use crate::tdz::name;
use crate::worker::{self, Worker};

/// The methods that a route file exports, in the order in which `Allow` names them.
pub const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

/// The name of the export by default.
pub(crate) const DEFAULT: &str = "default";

/// The modules of the web standards that the router imports.
pub(crate) const HEAD: &str = r#"import { serve } from "rt:web/serve";
import { called, type Host, type Place, type Route, routed } from "rt:web/router";
import { through } from "rt:web/middleware";
import type { Ctx } from "rt:web/context";
"#;
/// What the router imports for the site files.
const SITE_FILES: &str = "import { manifest, robots, sitemap } from \"rt:http/site_files\";\n";
/// What it imports for the social images.
const SOCIAL: &str = "import { socialImage } from \"rt:ui/social_route\";\n";
/// What the file of a social image may export besides what draws it.
const OF_IMAGE: [(&str, &str); 2] = [("size", "SIZE"), ("fonts", "FONTS")];
/// What it imports for the pages of the errors that no page throws.
const REFUSALS: &str =
    "import { guarded, type Refusals } from \"rt:web/router\";\nimport { Thrown } from \"rt:ui/page\";\n";
/// The start of the function that calls `inner` inside the middleware of a scope.
const WITHIN: &str = "
function within(ctx: Ctx, scope: number, inner: () => Promise<Response>): Promise<Response> {
  switch (scope) {
";
/// Its end, and the start of the function that calls the handler of a route.
const ANSWER: &str = "    default:
      return inner();
  }
}

function answer(ctx: Ctx, route: number, method: string, values: readonly string[]): Promise<Response> {
  switch (route) {
";
/// Its end, and what the server calls for each request.
pub(crate) const HANDLE: &str = "
const APPLICATION = routed({ hosts: HOSTS, tree: TREE, routes: ROUTES }, answer, within{refusals});

export function handle(): Promise<void> {
  return serve(APPLICATION);
}
";

/// The code of a project that no one has written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Router {
    /// Its text.
    pub text: String,
    /// The specifier with which it imports each file, and its index in the graph.
    pub modules: Vec<(String, usize)>,
    /// Where each part that names an export comes from. One may be inside another.
    pub origins: Vec<Origin>,
    /// The route files without a handler, and the middleware files without a middleware.
    pub diagnostics: Vec<GraphDiagnostic>,
    /// The routes whose pages the build makes.
    pub still: Vec<StillRoute>,
    /// The rules of the service worker of the site.
    pub worker: Option<Worker>,
    /// The style sheets of the pages, as [`Router::text`] writes them. Many pages have the same.
    pub(crate) styles: Vec<String>,
}

/// The style sheets of a page of some modules, as the router gives them to `rt:ui/page`; none when it has no sheet.
pub type StylesOf<'s> = dyn Fn(&[usize]) -> Option<String> + 's;

/// What the project gives to its pages.
#[derive(Clone, Copy)]
pub struct Given<'g> {
    /// Their style sheets.
    pub styles: &'g StylesOf<'g>,
    /// The address of the site, for the pages that the build makes; empty when the project does not say it.
    pub site: &'g str,
    /// Whether the build makes every page, for a site that is only files.
    pub is_static: bool,
}

/// The part of a text that imports or calls what a file exports, and the export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// Its bytes in [`Router::text`].
    pub call: Range<u32>,
    /// The code of an error of the part.
    pub code: &'static str,
    /// What the error says of the export, such as "`GET` is no handler of a route".
    pub what: String,
    /// The module that exports it.
    pub module: usize,
    /// The first byte of its name there.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
    /// The parameters of the pattern of a call that makes them of texts; that of a catch-all begins with `*`.
    pub parameters: Option<Vec<String>>,
}

/// The module of an export, and its place there.
pub(crate) type Export = (usize, Span);

/// What an error of a part says: its code, and what the export is not.
pub(crate) type What<'t> = (&'static str, &'t str);

/// A route file, with the place of each method that it exports. The `GET` of a page is its component, and that of a site
/// file its default export.
pub(crate) struct File {
    pub module: usize,
    pub methods: Vec<(&'static str, Export)>,
    pub page: Option<Page>,
    /// The function that makes a handler of a site file or of a social image.
    pub site: Option<&'static str>,
    /// What the file of a social image exports for it, with the start of the name that the router gives it.
    of_image: Vec<(&'static str, &'static str)>,
    /// The rules of the service worker, for the layout that has them.
    pub worker: Option<String>,
}

/// The function that makes the handler of a social image.
pub(crate) const IMAGE: &str = "socialImage";

/// What a site file or the one of a social image gives, for an error.
fn given(site: &str) -> &str {
    if site == IMAGE { "social image" } else { site }
}

impl File {
    fn of(graph: &Graph, module: usize, route: &Route, diagnostics: &mut Vec<GraphDiagnostic>) -> Self {
        if route.kind == EntryKind::Page {
            let (page, methods) = pages::page(graph, module, diagnostics);
            return Self { module, methods, page, site: None, of_image: Vec::new(), worker: None };
        }
        let mut found = BTreeMap::new();
        exports(graph, module, &mut found, &mut HashSet::new());
        let is_image = route.kind == EntryKind::SocialImage;
        let own = site_file(&route.file).map(|(name, _)| name).or(is_image.then_some(IMAGE));
        let of_image = OF_IMAGE.into_iter().filter(|(name, _)| is_image && found.contains_key(*name)).collect();
        let (site, methods) = if let Some(name) = own {
            if !found.contains_key(DEFAULT) {
                let message = format!("the file exports no {} by default", given(name));
                diagnostics.push(at_start(graph, module, codes::ROUTE_SITE_FILE, message));
            }
            (Some(name), found.get(DEFAULT).map(|export| (GET, *export)).into_iter().collect())
        } else {
            let own = methods(&found);
            if own.is_empty() {
                diagnostics.push(without_handler(graph, module));
            }
            (None, own)
        };
        Self { module, methods, page: None, site, of_image, worker: None }
    }

    /// The service worker with the rules `rules`, which a layout exports at `export`.
    pub fn of_worker(export: Export, rules: String) -> Self {
        let methods = vec![(GET, export)];
        Self { module: export.0, methods, page: None, site: None, of_image: Vec::new(), worker: Some(rules) }
    }

    /// What it asks of the build, for a page that it makes.
    pub fn still(&self) -> Option<Still> {
        self.page.as_ref()?.still
    }

    /// What the function of a social image, the file `at`, takes after the one that draws it.
    fn drawing(&self, at: usize) -> String {
        let named = self.of_image.iter().map(|(name, own)| format!("{name}: {own}${at}"));
        format!(", {{ {} }}", named.collect::<Vec<_>>().join(", "))
    }
}

/// A route: its host and its pattern, and the place of its file among those of the router.
pub(crate) struct Served<'r> {
    pub host: Option<&'r str>,
    pub pattern: &'r str,
    pub file: usize,
}

/// The methods among the exports of a route file.
fn methods(exports: &BTreeMap<String, Export>) -> Vec<(&'static str, Export)> {
    METHODS.iter().filter_map(|method| Some((*method, *exports.get(*method)?))).collect()
}

/// A method of a route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handler {
    /// The host whose requests it is for; none for those of any host.
    pub host: Option<String>,
    /// The pattern of its path.
    pub pattern: String,
    /// The method.
    pub method: &'static str,
    /// The module of the route file.
    pub file: usize,
    /// The module that has the export: another one when the file takes it with `export *`.
    pub module: usize,
    /// The modules of the middleware around it, from the outside in.
    pub middleware: Vec<usize>,
}

/// The methods of the endpoints among `routes`, the routes of a project with the graph `graph`.
#[must_use]
pub fn handlers(graph: &Graph, routes: &[Route]) -> Vec<Handler> {
    let steps = steps(graph, &mut Router::default());
    let mut scopes = Scopes::new(steps.iter().map(|step| step.0.clone()).collect());
    let mut handlers = Vec::new();
    for route in routes.iter().filter(|route| route.kind == EntryKind::Endpoint) {
        let Some(file) = graph.entries.iter().copied().find(|id| graph.modules[*id].path == route.file) else {
            continue;
        };
        let chain = scopes.of(&route.file).map_or(&[][..], |scope| &scopes.chains[scope]);
        let middleware: Vec<usize> = chain.iter().map(|step| steps[*step].1.0).collect();
        let mut found = BTreeMap::new();
        exports(graph, file, &mut found, &mut HashSet::new());
        handlers.extend(methods(&found).into_iter().map(|(method, (module, _))| Handler {
            host: route.host.clone(),
            pattern: route.pattern.clone(),
            method,
            file,
            module,
            middleware: middleware.clone(),
        }));
    }
    handlers
}

/// The files of the router, the place of each one by its path, and what is wrong with them.
#[derive(Default)]
struct Files<'r> {
    all: Vec<File>,
    places: BTreeMap<&'r str, usize>,
    diagnostics: Vec<GraphDiagnostic>,
}

impl<'r> Files<'r> {
    /// The place of the file of `route`; none when the graph does not have it.
    fn place(&mut self, graph: &Graph, route: &'r Route) -> Option<usize> {
        if let Some(file) = self.places.get(route.file.as_str()) {
            return Some(*file);
        }
        let module = graph.entries.iter().copied().find(|id| graph.modules[*id].path == route.file)?;
        self.all.push(File::of(graph, module, route, &mut self.diagnostics));
        self.places.insert(&route.file, self.all.len() - 1);
        Some(self.all.len() - 1)
    }
}

/// The router of the routes of `entries`, the entry points of a project with the graph `graph`; none without a route.
#[must_use]
pub fn router(graph: &Graph, entries: &Entries) -> Option<Router> {
    styled_router(graph, entries, Given { styles: &|_| None, site: "", is_static: false })
}

/// The same, whose pages have what the project gives them.
#[must_use]
pub fn styled_router(graph: &Graph, entries: &Entries, given: Given<'_>) -> Option<Router> {
    let Entries { routes, slots, intercepts, .. } = entries;
    let mut files = Files::default();
    let mut served: Vec<Served<'_>> = Vec::new();
    for route in routes {
        let file = files.place(graph, route)?;
        served.push(Served { host: route.host.as_deref(), pattern: &route.pattern, file });
    }
    let defaults: Vec<Route> = slots.iter().filter_map(Slot::default_page).collect();
    let intercepting = intercepts.iter().map(|one| &one.page);
    for page in slots.iter().flat_map(|slot| &slot.pages).chain(&defaults).chain(intercepting) {
        files.place(graph, page)?;
    }
    let Files { mut all, places, mut diagnostics } = files;
    if given.is_static {
        diagnostics.extend(still_site::prepare(graph, &mut all, &served));
    }
    diagnostics.extend(served.iter().filter_map(|route| all[route.file].still()?.check(graph, route.pattern)));
    let worker = worker::add(graph, &mut all, &mut served, &mut diagnostics);
    (!served.is_empty()).then(|| {
        let mut own = written(graph, (&all, &places), &served, (slots, intercepts, given));
        own.diagnostics.splice(0..0, diagnostics);
        own.worker = worker;
        own
    })
}

/// Imports what makes the answers of the pages, of those that the build makes for `site`, of the site files and of the
/// social images.
fn import_makers(text: &mut String, graph: &Graph, files: &[File], (site, is_static): (&str, bool)) {
    let is_cover = |id: &usize| graph.modules[*id].entry == Some(EntryKind::Layout);
    let has_pages = files.iter().any(|file| file.page.is_some()) || graph.entries.iter().any(is_cover);
    text.push_str(if has_pages { pages::HEAD } else { "" });
    if is_static || files.iter().any(|file| file.still().is_some()) {
        let has_shells = files.iter().filter_map(File::still).any(|still| still.is_partial);
        text.push_str(&still::head(site, has_shells));
    }
    let has = |is_wanted: fn(&str) -> bool| files.iter().filter_map(|file| file.site).any(is_wanted);
    text.push_str(if has(|site| site != IMAGE) { SITE_FILES } else { "" });
    text.push_str(if has(|site| site == IMAGE) { SOCIAL } else { "" });
    text.push_str(if is_static { still_site::head(files) } else { "" });
    text.push_str(worker::head(files));
}

/// Writes the middleware of each scope around what it is given.
fn write_within(router: &mut Router, scopes: &Scopes, steps: &[Middleware]) {
    router.text.push_str(WITHIN);
    for (at, chain) in scopes.chains.iter().enumerate() {
        line(&mut router.text, format_args!("    case {at}:"));
        router.text.push_str("      return ");
        router.around(chain, steps, |router| router.text.push_str("inner"));
        router.text.push_str(";\n");
    }
}

fn written(
    graph: &Graph,
    (files, places): (&[File], &BTreeMap<&str, usize>),
    served: &[Served<'_>],
    (slots, intercepts, Given { styles, site, is_static }): (&[Slot], &[Intercept], Given<'_>),
) -> Router {
    let mut router = Router { text: HEAD.to_owned(), ..Default::default() };
    import_makers(&mut router.text, graph, files, (site, is_static));
    let steps = steps(graph, &mut router);
    let has_size = |file: &File| file.of_image.contains(&OF_IMAGE[0]);
    let sized = |path: &str| places.get(path).map(|at| (*at, has_size(&files[*at])));
    let covers = covers(graph, &sized, &mut router);
    router.text.push_str(if covers.iter().any(|cover| cover.kind == Kind::Loading) { pages::LOADING } else { "" });
    let paths = served.iter().map(|route| graph.modules[files[route.file].module].path.as_str());
    let marks = marks(graph, files, (slots, intercepts), places);
    let (host, pattern, only) = (None, None, None);
    let slots = Slots { all: slots, files, places, marks: &marks, covers: &covers, host, pattern, styles, only };
    let mut refusals = Refusals::of(slots, paths);
    router.text.push_str(if refusals.is_some() { REFUSALS } else { "" });
    for (at, file) in files.iter().enumerate() {
        import_handlers(&mut router, at, file, &more_of(graph, files, served, at));
    }
    let mut tree = Tree::of_hosts(served.iter().map(|route| (route.host, route.pattern)));
    let mut scopes = Scopes::new(steps.iter().map(|step| step.0.clone()).collect());
    let own: Vec<Option<usize>> = files.iter().map(|file| scopes.of(&graph.modules[file.module].path)).collect();
    if let Some(refusals) = &refusals {
        refusals.reserve(&mut tree);
    }
    let middleware = scopes.places(&mut tree);
    write_tree(&mut router.text, &tree, &middleware);
    write_hosts(&mut router.text, &tree);
    if let Some(refusals) = &mut refusals {
        refusals.write(&mut router, &mut tree);
    }
    write_routes(&mut router.text, files, served, &own);
    write_within(&mut router, &scopes, &steps);
    router.text.push_str(ANSWER);
    for (at, Served { host, pattern, file }) in served.iter().enumerate() {
        let label = if at + 1 == served.len() { "default".to_owned() } else { format!("case {at}") };
        let chain = own[*file].map_or(&[][..], |scope| &scopes.chains[scope]);
        let path = &graph.modules[files[*file].module].path;
        let refusal = refusals.as_ref().and_then(|refusals| refusals.of_route(at));
        let slots = Slots { host: *host, pattern: Some(pattern), ..slots };
        let is_over = |one: &&Intercept| one.page.host.as_deref() == *host && is_same(&one.page.pattern, pattern);
        let over = intercepts.iter().filter(is_over).filter_map(|one| {
            let at = *places.get(one.page.file.as_str())?;
            let own = own[at].map_or(&[][..], |scope| &scopes.chains[scope]);
            Some(Over { one, at, chain: own.iter().copied().filter(|step| !chain.contains(step)).collect() })
        });
        let own = Around { chain, steps: &steps, slots, refusal, over: over.collect() };
        case(&mut router, &label, (at, pattern, path), (*file, &files[*file]), &own);
    }
    router.text.push_str("  }\n}\n");
    write_stills(&mut router, (graph, files), served, (&slots, is_static));
    write_end(&mut router, if refusals.is_some() { ", REFUSALS" } else { "" });
    router
}

/// Writes what the build calls to make its pages, and with `is_static` the other answers of a site without a server.
fn write_stills(
    router: &mut Router,
    (graph, files): (&Graph, &[File]),
    served: &[Served<'_>],
    (slots, is_static): (&Slots<'_>, bool),
) {
    for (at, Served { host, pattern, file }) in served.iter().enumerate() {
        let slots = Slots { host: *host, pattern: Some(pattern), ..*slots };
        let place = still::Place { route: at, host: *host, pattern };
        write_still(router, (*file, &files[*file]), place, (&slots, graph));
        if is_static {
            let more = more_of(graph, files, served, *file);
            still_site::write(router, (*file, &files[*file]), (at, pattern), &more);
        }
    }
}

/// The site file that lists the pages.
const SITEMAP: &str = "sitemap";

/// What the function that makes the handler of the file `at` takes after the one of the file.
fn more_of(graph: &Graph, files: &[File], served: &[Served<'_>], at: usize) -> String {
    match files[at].site {
        Some(SITEMAP) => text_pages(graph, files, served, at),
        Some(IMAGE) => files[at].drawing(at),
        _ => String::new(),
    }
}

/// What the function of the sitemap `at` takes after its own: the pages of Markdown and MDX of its host, but for those
/// whose paths have parameters.
fn text_pages(graph: &Graph, files: &[File], served: &[Served<'_>], at: usize) -> String {
    let host = served.iter().find(|route| route.file == at).and_then(|route| route.host);
    let is_listed = |route: &&Served<'_>| {
        let is_fixed = !route.pattern.contains("/:") && !route.pattern.contains("/*");
        route.host == host && is_fixed && text_of(&graph.modules[files[route.file].module].path).is_some()
    };
    let one = |route: &Served<'_>| {
        let has_metadata = files[route.file].page.as_ref().is_some_and(Page::has_metadata);
        let metadata = if has_metadata { format!(", metadata: METADATA${}", route.file) } else { String::new() };
        format!("{{ path: {:?}{metadata} }}", route.pattern)
    };
    let pages: Vec<String> = served.iter().filter(is_listed).map(one).collect();
    if pages.is_empty() { String::new() } else { format!(", [{}]", pages.join(", ")) }
}

/// Writes the functions of the page `file` of `place` when the build makes it.
fn write_still(
    router: &mut Router,
    (at, file): (usize, &File),
    place: still::Place<'_>,
    (slots, graph): (&Slots<'_>, &Graph),
) {
    let Some((page, still)) = file.page.as_ref().zip(file.still()) else { return };
    let (parameters, names) = parameters(place.pattern);
    let path = &graph.modules[file.module].path;
    let (slots, covers) = (*slots, slots.covers);
    let call = Call { page, at, path, parameters: &parameters, names: &names, slots, is_instead: false };
    still.write(router, (at, place), |router| call.write(router, covers));
}

/// The style sheets of the pages and the function that answers a request.
fn write_end(router: &mut Router, refusals: &str) {
    for (at, styles) in std::mem::take(&mut router.styles).iter().enumerate() {
        line(&mut router.text, format_args!("\nconst STYLES${at} = {styles};"));
    }
    router.text.push_str(&HANDLE.replace("{refusals}", refusals));
}

/// A middleware file: its folder, and the default export in its module.
type Middleware = (Step, (usize, Span));

/// The middleware files of a project, from the outside in. The router imports each one as `M$` and its place in the list.
fn steps(graph: &Graph, router: &mut Router) -> Vec<Middleware> {
    let mut steps: Vec<Middleware> = Vec::new();
    for module in graph.entries.iter().copied() {
        let GraphModule { path, entry: Some(EntryKind::Middleware), .. } = &graph.modules[module] else { continue };
        let mut found = BTreeMap::new();
        exports(graph, module, &mut found, &mut HashSet::new());
        if let Some(at) = found.get(DEFAULT) {
            steps.push((Step::new(path), *at));
        } else {
            let message = "the file exports no middleware by default".to_owned();
            router.diagnostics.push(at_start(graph, module, codes::ROUTE_MIDDLEWARE, message));
        }
    }
    steps.sort_by(|(one, _), (other, _)| one.cmp(other));
    for (at, (_, (module, span))) in steps.iter().enumerate() {
        let specifier = format!("rt:middleware/{at}");
        router.text.push_str("import ");
        router.named(&format!("M${at}"), MIDDLEWARE, (*module, *span), None);
        line(&mut router.text, format_args!(" from {specifier:?};"));
        router.modules.push((specifier, *module));
    }
    steps
}

/// The method that a page answers with its component.
pub(crate) const GET: &str = "GET";

/// What the default export of a middleware file is not when its call is wrong.
const MIDDLEWARE: What<'static> = (codes::ROUTE_MIDDLEWARE, "the default export is no middleware of this folder");

fn no_handler(method: &str) -> String {
    format!("`{method}` is no handler of a route")
}

fn handler(what: &str) -> What<'_> {
    (codes::ROUTE_HANDLER, what)
}

/// The import of the methods of the route file `at`, and of what it has as a page. `more` goes after the function of a
/// site file.
fn import_handlers(router: &mut Router, at: usize, file: &File, more: &str) {
    if let Some((rules, (_, export))) = file.worker.as_ref().zip(file.methods.first()) {
        return worker::write(router, at, rules, *export);
    }
    let of_page = file.page.as_ref().map(|page| page.imported(at)).unwrap_or_default();
    router.text.push_str("import { ");
    router.text.push_str(&of_page.join(", "));
    let handlers = file.methods.iter().filter(|(method, _)| file.page.is_none() || *method != GET);
    for (place, (method, export)) in handlers.enumerate() {
        router.text.push_str(if place == 0 && of_page.is_empty() { "" } else { ", " });
        let import =
            file.site.map_or_else(|| format!("{method} as {method}${at}"), |_| format!("default as SITE${at}"));
        router.named(&import, handler(&no_handler(method)), *export, None);
    }
    for (name, own) in &file.of_image {
        let _ = write!(router.text, ", {name} as {own}${at}");
    }
    let specifier = format!("rt:route/{at}");
    line(&mut router.text, format_args!(" }} from {specifier:?};"));
    router.modules.push((specifier, file.module));
    if let Some((name, (_, export))) = file.site.zip(file.methods.first()) {
        line(&mut router.text, format_args!("const GET${at} ="));
        let what = format!("the default export gives no {}", given(name));
        router.named(&format!("  {name}(SITE${at}{more})"), (codes::ROUTE_SITE_FILE, &what), *export, None);
        router.text.push_str(";\n");
    }
}

impl Router {
    /// Writes `text`, which names the export at `export`.
    pub(crate) fn named(&mut self, text: &str, what: What<'_>, export: Export, parameters: Option<&[String]>) {
        let start = self.text.len();
        self.text.push_str(text);
        self.origin(start, what, export, parameters);
    }

    /// Says that the text from the byte `start` on is about the export at `export`.
    pub(crate) fn origin(
        &mut self,
        start: usize,
        (code, what): What<'_>,
        export: Export,
        parameters: Option<&[String]>,
    ) {
        let call = position(&self.text[..start])..position(&self.text);
        let (module, span) = export;
        let (start, end) = (offset(span.lo), offset(span.hi));
        let (what, parameters) = (what.to_owned(), parameters.map(<[String]>::to_vec));
        self.origins.push(Origin { call, code, what, module, start, end, parameters });
    }

    /// Writes what `inner` writes inside the calls of the middleware of `chain`, the first one outside.
    fn around(&mut self, chain: &[usize], steps: &[Middleware], inner: impl FnOnce(&mut Self)) {
        for (place, step) in chain.iter().enumerate() {
            self.text.push_str(if place == 0 { "" } else { "(ctx) => " });
            self.named(&format!("through(ctx, M${step}"), MIDDLEWARE, steps[*step].1, None);
            self.text.push_str(", ");
        }
        inner(self);
        self.text.push_str(&")".repeat(chain.len()));
    }
}

/// Writes what does not end its line.
pub(crate) fn part(text: &mut String, written: std::fmt::Arguments<'_>) {
    text.write_fmt(written).expect("a text takes what is written in it");
}

/// Adds a line to `text`.
pub(crate) fn line(text: &mut String, written: std::fmt::Arguments<'_>) {
    writeln!(text, "{written}").expect("a text takes what is written in it");
}

/// The list of some texts, as a program writes it.
fn list<'t>(texts: impl Iterator<Item = &'t str>) -> String {
    let texts: Vec<String> = texts.map(|text| format!("{text:?}")).collect();
    format!("[{}]", texts.join(", "))
}

/// A place or a scope of the router, which has -1 for none.
pub(crate) fn number(place: Option<usize>) -> String {
    place.map_or_else(|| "-1".to_owned(), |place| place.to_string())
}

fn write_tree(text: &mut String, tree: &Tree, scopes: &[Option<usize>]) {
    line(text, format_args!("\nconst TREE = comptime((): readonly Place[] => ["));
    for (Node { route, fixed, parameter, rest }, scope) in tree.nodes.iter().zip(scopes) {
        // The router looks for a segment by the order of the texts of a program, which is the one of UTF-16.
        let mut fixed: Vec<&(String, usize)> = fixed.iter().collect();
        fixed.sort_by(|(one, _), (other, _)| one.encode_utf16().cmp(other.encode_utf16()));
        let names = list(fixed.iter().map(|(name, _)| name.as_str()));
        let after: Vec<String> = fixed.iter().map(|(_, place)| place.to_string()).collect();
        let after = after.join(", ");
        line(text, format_args!("  {{"));
        line(text, format_args!("    route: {}, fixed: {names}, after: [{after}],", number(*route)));
        let (parameter, rest, scope) = (number(*parameter), number(*rest), number(*scope));
        line(text, format_args!("    parameter: {parameter}, rest: {rest}, scope: {scope},"));
        line(text, format_args!("  }},"));
    }
    line(text, format_args!("]);"));
}

/// Writes the root of the routes of each host.
fn write_hosts(text: &mut String, tree: &Tree) {
    line(text, format_args!("const HOSTS = comptime((): readonly Host[] => ["));
    for (host, root) in &tree.hosts {
        line(text, format_args!("  {{ name: {host:?}, root: {root} }},"));
    }
    line(text, format_args!("]);"));
}

/// What goes around the handlers of a route.
struct Around<'a> {
    /// The middleware of its file, among all of `steps`.
    chain: &'a [usize],
    steps: &'a [Middleware],
    /// The layouts and the error pages, with what goes in their slots.
    slots: Slots<'a>,
    /// The list of the pages for its errors 401, 403 and 404.
    refusal: Option<usize>,
    /// The pages that intercept its address, those of the innermost layouts first.
    over: Vec<Over<'a>>,
}

/// A page that intercepts the address of a route.
struct Over<'a> {
    one: &'a Intercept,
    /// The place of its file among those of the router.
    at: usize,
    /// The middleware of its file that is not around the route too.
    chain: Vec<usize>,
}

/// Writes the question of whether the browser has the layout of `over` on the screen, and the answer with its page.
fn write_over(router: &mut Router, Over { one, at, chain }: &Over<'_>, own: &Around<'_>) {
    let Some(page) = &own.slots.files[*at].page else { return };
    let covers = own.slots.covers;
    let layouts = layouts_of(&around(covers, &one.parent)).unwrap_or_default();
    let _ = write!(router.text, "over(ctx, {layouts}, values) ? ");
    router.around(chain, own.steps, |router| {
        router.text.push_str(if chain.is_empty() { "" } else { "(ctx) => " });
        let (parameters, names) = parameters(&one.page.pattern);
        let (parameters, names, path) = (parameters.as_slice(), names.as_str(), one.page.file.as_str());
        let call = Call { page, at: *at, path, parameters, names, slots: own.slots, is_instead: one.slot.is_none() };
        call.write_over(router, covers, one);
    });
    router.text.push_str(" : ");
}

/// The part of `answer` for the route `label`, which calls the function of the method of a request inside the middleware
/// of its file.
fn case(
    router: &mut Router,
    label: &str,
    (route, pattern, path): (usize, &str, &str),
    (number, file): (usize, &File),
    own: &Around<'_>,
) {
    let (parameters, names) = parameters(pattern);
    line(&mut router.text, format_args!("    {label}:"));
    for (place, (method, export)) in file.methods.iter().enumerate() {
        // `routed` gives no method that the route does not export, so the last one needs no question.
        let is_last = place + 1 == file.methods.len();
        if !is_last {
            line(&mut router.text, format_args!("      if (method === {method:?}) {{"));
        }
        router.text.push_str(if is_last { "      return " } else { "        return " });
        router.around(own.chain, own.steps, |router| {
            router.text.push_str(if own.chain.is_empty() { "" } else { "(ctx) => " });
            if let Some(page) = file.page.as_ref().filter(|_| *method == GET) {
                own.over.iter().for_each(|over| write_over(router, over, own));
                if let Some(still) = page.still {
                    let place = still::Place { route, host: own.slots.host, pattern };
                    return still.write_call(router, number, place);
                }
                let (at, parameters, names) = (number, parameters.as_slice(), names.as_str());
                let call = Call { page, at, path, parameters, names, slots: own.slots, is_instead: false };
                return call.write(router, own.slots.covers);
            }
            let call = format!("called(ctx, {method}${number}, {names}, values)");
            if let Some(refusal) = own.refusal {
                let _ = write!(router.text, "guarded(ctx, REFUSALS, {refusal}, () => ");
            }
            router.named(&call, handler(&no_handler(method)), *export, Some(&parameters));
            router.text.push_str(if own.refusal.is_some() { ")" } else { "" });
        });
        router.text.push_str(if is_last { ";\n" } else { ";\n      }\n" });
    }
}

/// The parameters of `pattern`, and the list of them as a program writes it.
pub(crate) fn parameters(pattern: &str) -> (Vec<String>, String) {
    let is_parameter = |segment: &&str| segment.starts_with([':', '*']);
    let own = pattern.split('/').filter(is_parameter);
    let own: Vec<String> = own.map(|segment| segment.strip_prefix(':').unwrap_or(segment).to_owned()).collect();
    let names = list(own.iter().map(String::as_str));
    (own, names)
}

/// Writes the list of the routes, whose files have the scopes `own`.
fn write_routes(text: &mut String, files: &[File], served: &[Served<'_>], own: &[Option<usize>]) {
    line(text, format_args!("const ROUTES = comptime((): readonly Route[] => ["));
    for Served { pattern, file, .. } in served {
        let methods = list(files[*file].methods.iter().map(|(method, _)| *method));
        line(text, format_args!("  {{ pattern: {pattern:?}, methods: {methods}, scope: {} }},", number(own[*file])));
    }
    line(text, format_args!("]);"));
}

/// How many bytes `text` has.
fn position(text: &str) -> u32 {
    u32::try_from(text.len()).expect("a router under 4 GiB")
}

fn without_handler(graph: &Graph, module: usize) -> GraphDiagnostic {
    let message = format!("the route exports no function for a method: {}", METHODS.join(", "));
    at_start(graph, module, codes::ROUTE_EMPTY, message)
}

pub(crate) fn at_start(graph: &Graph, module: usize, code: &'static str, message: String) -> GraphDiagnostic {
    GraphDiagnostic { code, message, module: graph.modules[module].path.clone(), index: module, start: 0, end: 0 }
}

/// Adds to `found` the values that `module` exports and `found` does not have. Those of `export *` come after its own.
pub(crate) fn exports(
    graph: &Graph,
    module: usize,
    found: &mut BTreeMap<String, (usize, Span)>,
    seen: &mut HashSet<usize>,
) {
    let Some(program) = graph.modules[module].program.as_ref().filter(|_| seen.insert(module)) else { return };
    let mut own = Vec::new();
    let mut others = Vec::new();
    for item in &program.body {
        let ModuleItem::ModuleDecl(decl) = item else { continue };
        match decl {
            ModuleDecl::ExportDecl(export) => declared(&export.decl, &mut own),
            ModuleDecl::ExportNamed(named) if !named.type_only => {
                own.extend(named.specifiers.iter().filter_map(|specifier| match specifier {
                    ExportSpecifier::Named(named) if !named.is_type_only => {
                        Some((name(named.exported.as_ref().unwrap_or(&named.orig)), named.span))
                    }
                    _ => None,
                }));
            }
            ModuleDecl::ExportDefaultExpr(export) => own.push((DEFAULT.to_owned(), export.expr.span())),
            ModuleDecl::ExportDefaultDecl(export) => own.push((DEFAULT.to_owned(), export.span)),
            ModuleDecl::ExportAll(all) if !all.type_only => others.push(offset(all.src.span.lo)),
            _ => {}
        }
    }
    // `export *` has every export but the one by default.
    let is_first = seen.len() == 1;
    for (name, span) in own.into_iter().filter(|(name, _)| is_first || name != DEFAULT) {
        found.entry(name).or_insert((module, span));
    }
    let stars = graph.modules[module].imports.iter().filter(|edge| others.contains(&edge.start));
    for target in stars.filter_map(|edge| edge.target) {
        exports(graph, target, found, seen);
    }
}

/// Adds the names of the values that `decl` declares.
fn declared(decl: &Decl, into: &mut Vec<(String, Span)>) {
    match decl {
        Decl::Fn(function) => into.push((function.ident.sym.to_string(), function.ident.span)),
        Decl::Class(class) => into.push((class.ident.sym.to_string(), class.ident.span)),
        Decl::Var(var) => var.decls.iter().for_each(|declarator| bound(&declarator.name, into)),
        _ => {}
    }
}

/// Adds the names that a pattern binds.
fn bound(pattern: &Pat, into: &mut Vec<(String, Span)>) {
    match pattern {
        Pat::Ident(ident) => into.push((ident.id.sym.to_string(), ident.id.span)),
        Pat::Array(array) => array.elems.iter().flatten().for_each(|element| bound(element, into)),
        Pat::Rest(rest) => bound(&rest.arg, into),
        Pat::Assign(assign) => bound(&assign.left, into),
        Pat::Object(object) => object.props.iter().for_each(|prop| match prop {
            ObjectPatProp::KeyValue(held) => bound(&held.value, into),
            ObjectPatProp::Assign(assign) => into.push((assign.key.sym.to_string(), assign.key.span())),
            ObjectPatProp::Rest(rest) => bound(&rest.arg, into),
        }),
        Pat::Invalid(_) | Pat::Expr(_) => {}
    }
}
