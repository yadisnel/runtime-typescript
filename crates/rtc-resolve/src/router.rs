//! The router of a project (033 `contracts/router.md`): the text of the module that calls the functions that the files of
//! `src/routes/` export with the name of a method, inside the middleware of their folders.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;

use rtc_swc::ast::{Decl, ExportSpecifier, ModuleDecl, ModuleItem, ObjectPatProp, Pat};
use rtc_swc::common::{Span, Spanned as _};

use crate::codes;
use crate::entries::EntryKind;
use crate::graph::{Graph, GraphDiagnostic, GraphModule, offset};
use crate::route_tree::{Node, Tree};
use crate::routes::Route;
use crate::scopes::{Scopes, Step};
use crate::tdz::name;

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
pub(crate) const HANDLE: &str = "  }
}

const APPLICATION = routed({ hosts: HOSTS, tree: TREE, routes: ROUTES }, answer, within);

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
}

/// The part of a text that imports or calls what a file exports, and the export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// Its bytes in [`Router::text`].
    pub call: Range<u32>,
    /// The method of the handler; none for a middleware, which is the default export.
    pub method: Option<&'static str>,
    /// The module that exports it.
    pub module: usize,
    /// The first byte of its name there.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
    /// The parameters of the pattern that a handler is called with; that of a catch-all begins with `*`.
    pub parameters: Vec<String>,
}

/// A route file, with the place of each method that it exports.
struct File {
    module: usize,
    methods: Vec<(&'static str, (usize, Span))>,
}

/// A route: its host and its pattern, and the place of its file among those of the router.
struct Served<'r> {
    host: Option<&'r str>,
    pattern: &'r str,
    file: usize,
}

/// The router of the endpoints among `routes`, the routes of a project with the graph `graph`; none without one.
#[must_use]
pub fn router(graph: &Graph, routes: &[Route]) -> Option<Router> {
    let endpoints: Vec<&Route> = routes.iter().filter(|route| route.kind == EntryKind::Endpoint).collect();
    let mut places: BTreeMap<&str, usize> = BTreeMap::new();
    let mut files: Vec<File> = Vec::new();
    let mut served: Vec<Served<'_>> = Vec::new();
    for route in endpoints {
        let file = if let Some(file) = places.get(route.file.as_str()) {
            *file
        } else {
            let mut entries = graph.entries.iter().copied();
            let module = entries.find(|id| graph.modules[*id].path == route.file)?;
            files.push(File { module, methods: methods(graph, module) });
            places.insert(&route.file, files.len() - 1);
            files.len() - 1
        };
        served.push(Served { host: route.host.as_deref(), pattern: &route.pattern, file });
    }
    (!served.is_empty()).then(|| written(graph, &files, &served))
}

fn written(graph: &Graph, files: &[File], served: &[Served<'_>]) -> Router {
    let mut router = Router { text: HEAD.to_owned(), ..Default::default() };
    let steps = steps(graph, &mut router);
    for (at, file) in files.iter().enumerate() {
        handlers(&mut router, at, file);
        if file.methods.is_empty() {
            router.diagnostics.push(without_handler(graph, file.module));
        }
    }
    let mut tree = Tree::of_hosts(served.iter().map(|route| (route.host, route.pattern)));
    let mut scopes = Scopes::new(steps.iter().map(|step| step.0.clone()).collect());
    let own: Vec<Option<usize>> = files.iter().map(|file| scopes.of(&graph.modules[file.module].path)).collect();
    let places = scopes.places(&mut tree);
    write_tree(&mut router.text, &tree, &places);
    write_hosts(&mut router.text, &tree);
    line(&mut router.text, format_args!("const ROUTES: readonly Route[] = ["));
    for Served { pattern, file, .. } in served {
        let methods = list(files[*file].methods.iter().map(|(method, _)| *method));
        line(
            &mut router.text,
            format_args!("  {{ pattern: {pattern:?}, methods: {methods}, scope: {} }},", number(own[*file])),
        );
    }
    line(&mut router.text, format_args!("];"));
    router.text.push_str(WITHIN);
    for (at, chain) in scopes.chains.iter().enumerate() {
        line(&mut router.text, format_args!("    case {at}:"));
        router.text.push_str("      return ");
        router.around(chain, &steps, |router| router.text.push_str("inner"));
        router.text.push_str(";\n");
    }
    router.text.push_str(ANSWER);
    for (at, Served { pattern, file, .. }) in served.iter().enumerate() {
        let label = if at + 1 == served.len() { "default".to_owned() } else { format!("case {at}") };
        let chain = own[*file].map_or(&[][..], |scope| &scopes.chains[scope]);
        case(&mut router, &label, pattern, (*file, &files[*file]), (chain, &steps));
    }
    router.text.push_str(HANDLE);
    router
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
        router.named(&format!("M${at}"), None, (*module, *span), &[]);
        line(&mut router.text, format_args!(" from {specifier:?};"));
        router.modules.push((specifier, *module));
    }
    steps
}

/// The import of the methods of the route file `at`.
fn handlers(router: &mut Router, at: usize, file: &File) {
    router.text.push_str("import { ");
    for (place, (method, export)) in file.methods.iter().enumerate() {
        router.text.push_str(if place == 0 { "" } else { ", " });
        router.named(&format!("{method} as {method}${at}"), Some(*method), *export, &[]);
    }
    let specifier = format!("rt:route/{at}");
    line(&mut router.text, format_args!(" }} from {specifier:?};"));
    router.modules.push((specifier, file.module));
}

impl Router {
    /// Writes `text`, which names the export at `export`.
    fn named(&mut self, text: &str, method: Option<&'static str>, export: (usize, Span), parameters: &[String]) {
        let start = position(&self.text);
        self.text.push_str(text);
        let call = start..position(&self.text);
        let (module, span) = export;
        let (start, end) = (offset(span.lo), offset(span.hi));
        self.origins.push(Origin { call, method, module, start, end, parameters: parameters.to_vec() });
    }

    /// Writes what `inner` writes inside the calls of the middleware of `chain`, the first one outside.
    fn around(&mut self, chain: &[usize], steps: &[Middleware], inner: impl FnOnce(&mut Self)) {
        for (place, step) in chain.iter().enumerate() {
            self.text.push_str(if place == 0 { "" } else { "(ctx) => " });
            self.named(&format!("through(ctx, M${step}"), None, steps[*step].1, &[]);
            self.text.push_str(", ");
        }
        inner(self);
        self.text.push_str(&")".repeat(chain.len()));
    }
}

/// Adds a line to `text`.
fn line(text: &mut String, written: std::fmt::Arguments<'_>) {
    writeln!(text, "{written}").expect("a text takes what is written in it");
}

/// The list of some texts, as a program writes it.
fn list<'t>(texts: impl Iterator<Item = &'t str>) -> String {
    let texts: Vec<String> = texts.map(|text| format!("{text:?}")).collect();
    format!("[{}]", texts.join(", "))
}

/// A place or a scope of the router, which has -1 for none.
fn number(place: Option<usize>) -> String {
    place.map_or_else(|| "-1".to_owned(), |place| place.to_string())
}

fn write_tree(text: &mut String, tree: &Tree, scopes: &[Option<usize>]) {
    line(text, format_args!("\nconst TREE: readonly Place[] = ["));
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
    line(text, format_args!("];"));
}

/// Writes the root of the routes of each host.
fn write_hosts(text: &mut String, tree: &Tree) {
    line(text, format_args!("const HOSTS: readonly Host[] = ["));
    for (host, root) in &tree.hosts {
        line(text, format_args!("  {{ name: {host:?}, root: {root} }},"));
    }
    line(text, format_args!("];"));
}

/// The part of `answer` for the route `label`, which calls the function of the method of a request inside the middleware
/// of its file.
fn case(
    router: &mut Router,
    label: &str,
    pattern: &str,
    (number, file): (usize, &File),
    (chain, steps): (&[usize], &[Middleware]),
) {
    let is_parameter = |segment: &&str| segment.starts_with([':', '*']);
    let parameters: Vec<String> = pattern
        .split('/')
        .filter(is_parameter)
        .map(|segment| segment.strip_prefix(':').unwrap_or(segment).to_owned())
        .collect();
    let names = list(parameters.iter().map(String::as_str));
    line(&mut router.text, format_args!("    {label}:"));
    for (place, (method, export)) in file.methods.iter().enumerate() {
        // `routed` gives no method that the route does not export, so the last one needs no question.
        let is_last = place + 1 == file.methods.len();
        if !is_last {
            line(&mut router.text, format_args!("      if (method === {method:?}) {{"));
        }
        router.text.push_str(if is_last { "      return " } else { "        return " });
        router.around(chain, steps, |router| {
            router.text.push_str(if chain.is_empty() { "" } else { "(ctx) => " });
            let call = format!("called(ctx, {method}${number}, {names}, values)");
            router.named(&call, Some(*method), *export, &parameters);
        });
        router.text.push_str(if is_last { ";\n" } else { ";\n      }\n" });
    }
}

/// How many bytes `text` has.
fn position(text: &str) -> u32 {
    u32::try_from(text.len()).expect("a router under 4 GiB")
}

fn without_handler(graph: &Graph, module: usize) -> GraphDiagnostic {
    let message = format!("the route exports no function for a method: {}", METHODS.join(", "));
    at_start(graph, module, codes::ROUTE_EMPTY, message)
}

fn at_start(graph: &Graph, module: usize, code: &'static str, message: String) -> GraphDiagnostic {
    GraphDiagnostic { code, message, module: graph.modules[module].path.clone(), index: module, start: 0, end: 0 }
}

/// The methods that the module `module` exports, with the module and the place of each export.
fn methods(graph: &Graph, module: usize) -> Vec<(&'static str, (usize, Span))> {
    let mut found = BTreeMap::new();
    exports(graph, module, &mut found, &mut HashSet::new());
    METHODS.iter().filter_map(|method| Some((*method, *found.get(*method)?))).collect()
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
