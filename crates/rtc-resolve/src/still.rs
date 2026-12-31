//! The pages that the build makes: what a page exports to be one of them, and the functions with
//! which the build makes it and the server gives it.

use std::collections::BTreeMap;

use rtc_swc::ast::{Decl, Expr, Lit, ModuleDecl, ModuleItem, Pat, VarDeclarator};
use rtc_swc::common::Span;

use crate::codes;
use crate::graph::{Graph, GraphDiagnostic, offset};
use crate::router::{Export, Router, What, at_start, line, parameters, part};

/// What the router has for the pages that the build makes of the site at `site`. `has_shells` says whether some have holes.
pub(crate) fn head(site: &str, has_shells: bool) -> String {
    let shells = if has_shells { "import { shell, startShell } from \"rt:ui/shell\";\n" } else { "" };
    format!(
        "{shells}import {{ segment, segments, start, still, taken }} from \"rt:ui/still\";\nconst STILL_SITE = {site:?};\n"
    )
}

pub(crate) const PRERENDER: &str = "prerender";
pub(crate) const REVALIDATE: &str = "revalidate";
pub(crate) const PATHS: &str = "paths";

const NO_PERIOD: What<'static> = (codes::ROUTE_PAGE, "`revalidate` is no duration, such as \"10m\"");
const NO_PATHS: What<'static> = (codes::ROUTE_PAGE, "`paths` does not give the parameters of this page");

/// What a page exports for the build to make it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Still {
    /// What asks for it, `prerender` or `revalidate`: the place of its errors.
    asks: Export,
    /// Whether only its shell is of the build.
    pub is_partial: bool,
    revalidate: Option<Export>,
    paths: Option<Export>,
}

/// A route whose pages the build makes, with the place of the export that asks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StillRoute {
    /// The number of its functions, `start$` and `take$`.
    pub number: usize,
    /// The module of the export.
    pub module: usize,
    /// The first byte of its name there.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
}

/// Where a page is served: its place among the routes, its host and its pattern.
#[derive(Clone, Copy)]
pub(crate) struct Place<'p> {
    pub route: usize,
    pub host: Option<&'p str>,
    pub pattern: &'p str,
}

impl Place<'_> {
    /// The pattern with the host of a route that has one, as in `//admin.example.com/users`.
    fn address(self) -> String {
        self.host.map_or_else(|| self.pattern.to_owned(), |host| format!("//{host}{}", self.pattern))
    }
}

/// The value with which `module` declares the constant whose name is at `at`.
pub(crate) fn value(graph: &Graph, (module, at): Export) -> Option<&Expr> {
    let program = graph.modules[module].program.as_ref()?;
    let declared = program.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => Some(&export.decl),
        _ => None,
    });
    let constants = declared.filter_map(|decl| if let Decl::Var(var) = decl { Some(&var.decls) } else { None });
    let is_it = |one: &&VarDeclarator| matches!(&one.name, Pat::Ident(name) if name.id.span == at);
    constants.flatten().find(is_it)?.init.as_deref()
}

/// What `code` says of an export.
pub(crate) fn wrong(graph: &Graph, (module, span): Export, code: &'static str, message: &str) -> GraphDiagnostic {
    let first = at_start(graph, module, code, message.to_owned());
    GraphDiagnostic { start: offset(span.lo), end: offset(span.hi), ..first }
}

/// What `prerender` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// A page for each request.
    Nothing,
    /// The whole page.
    Whole,
    /// Its shell.
    Partial,
}

/// The text of `prerender` for a page with holes.
pub(crate) const PARTIAL: &str = "partial";

/// What `prerender` asks for; nothing when the compiler cannot read it.
pub(crate) fn asked(graph: &Graph, export: Export) -> Option<Asked> {
    match value(graph, export)? {
        Expr::Lit(Lit::Bool(asks)) => Some(if asks.value { Asked::Whole } else { Asked::Nothing }),
        Expr::Lit(Lit::Str(asks)) if asks.value == *PARTIAL => Some(Asked::Partial),
        _ => None,
    }
}

impl Still {
    /// What a page with the exports `found` asks of the build; nothing when it is made for each request.
    pub fn of(graph: &Graph, found: &BTreeMap<String, Export>, diagnostics: &mut Vec<GraphDiagnostic>) -> Option<Self> {
        let export = |name: &str| found.get(name).copied();
        let (prerender, revalidate, paths) = (export(PRERENDER), export(REVALIDATE), export(PATHS));
        let asked = prerender.map(|export| (export, asked(graph, export)));
        if let Some((export, None)) = asked {
            let message = "`prerender` is written `true`, `false` or `\"partial\"`, for the build to know it";
            diagnostics.push(wrong(graph, export, codes::ROUTE_PAGE, message));
        }
        if let Some((export, Some(Asked::Nothing))) = asked
            && revalidate.is_some()
        {
            let message = "a page with `revalidate` is one that the build makes";
            diagnostics.push(wrong(graph, export, codes::ROUTE_PAGE, message));
        }
        let is_partial = asked.is_some_and(|(_, asks)| asks == Some(Asked::Partial));
        let is_whole = |(_, asks): &(Export, Option<Asked>)| *asks == Some(Asked::Whole);
        let asks = asked.filter(|asked| is_partial || is_whole(asked)).map(|(export, _)| export).or(revalidate)?;
        Some(Self { asks, is_partial, revalidate, paths })
    }

    /// A page that does not ask for it, with the component `component`, in a site that is only files.
    pub fn whole(component: Export, paths: Option<Export>) -> Self {
        Self { asks: component, is_partial: false, revalidate: None, paths }
    }

    /// The same page, all of which the build makes.
    pub fn without_holes(self) -> Self {
        Self { is_partial: false, ..self }
    }

    /// What is wrong with a page of the pattern `pattern`: one with parameters says which ones the build gives them.
    pub fn check(&self, graph: &Graph, pattern: &str) -> Option<GraphDiagnostic> {
        let needs = self.paths.is_none() && !parameters(pattern).0.is_empty();
        let message = "the build makes this page for the parameters that `paths` gives, and there is no `paths`";
        needs.then(|| wrong(graph, self.asks, codes::ROUTE_PAGE, message))
    }

    /// What the router imports from the page `at` for it.
    pub fn imported(&self, at: usize) -> Vec<String> {
        let names = [(REVALIDATE, "REVALIDATE", self.revalidate), (PATHS, "PATHS", self.paths)];
        let there = names.iter().filter(|(.., export)| export.is_some());
        there.map(|(name, own, _)| format!("{name} as {own}${at}")).collect()
    }

    /// Writes the call that answers with the page `at` of `place`, which `page$` makes.
    pub fn write_call(&self, router: &mut Router, at: usize, place: Place<'_>) {
        let (address, route) = (place.address(), place.route);
        let answer = if self.is_partial { "shell" } else { "still" };
        part(&mut router.text, format_args!("{answer}(ctx, STILL_SITE, {address:?}, values, "));
        self.write_period(router, at);
        part(&mut router.text, format_args!(", page${route})"));
    }

    /// Writes the functions of the page `at` of `place`: `page$`, whose body is what `page` writes, and the two that the
    /// build calls.
    pub fn write(&self, router: &mut Router, (at, place): (usize, Place<'_>), page: impl FnOnce(&mut Router)) {
        let route = place.route;
        let head = format!("\nfunction page${route}(ctx: Ctx, values: readonly string[]): Promise<Response> {{");
        line(&mut router.text, format_args!("{head}"));
        router.text.push_str("  return ");
        page(router);
        router.text.push_str(";\n}\n");
        line(&mut router.text, format_args!("\nexport function start${route}(): Promise<void> {{"));
        let start = if self.is_partial { "startShell" } else { "start" };
        part(&mut router.text, format_args!("  return {start}(STILL_SITE, {:?}, ", place.address()));
        self.write_period(router, at);
        router.text.push_str(", ");
        self.write_paths(router, at, place.pattern);
        line(&mut router.text, format_args!(", page${route});\n}}"));
        write_taken(router, route, self.asks);
    }

    /// Writes the period after which the page is made again.
    fn write_period(&self, router: &mut Router, at: usize) {
        match self.revalidate {
            Some(export) => router.named(&format!("REVALIDATE${at}"), NO_PERIOD, export, None),
            None => router.text.push_str("null"),
        }
    }

    /// Writes the function that gives the values of the parameters of each page.
    fn write_paths(&self, router: &mut Router, at: usize, pattern: &str) {
        let (names, _) = parameters(pattern);
        let Some(paths) = self.paths.filter(|_| !names.is_empty()) else {
            return router.text.push_str("async () => [[]]");
        };
        let given = |name: &String| match name.strip_prefix('*') {
            Some(name) => format!("...segments(given[{name:?}])"),
            None => format!("segment(given[{name:?}])"),
        };
        let values: Vec<String> = names.iter().map(given).collect();
        let call = format!("async () => (await PATHS${at}()).map((given) => [{}])", values.join(", "));
        router.named(&call, NO_PATHS, paths, None);
    }
}

/// Writes the function that gives what the build made for the route `route`, which the export `asks` asks for.
pub(crate) fn write_taken(router: &mut Router, route: usize, (module, span): Export) {
    line(&mut router.text, format_args!("\nexport function take${route}(): string {{\n  return taken();\n}}"));
    let Span { lo, hi, .. } = span;
    router.still.push(StillRoute { number: route, module, start: offset(lo), end: offset(hi) });
}
