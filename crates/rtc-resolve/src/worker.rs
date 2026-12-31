//! The service worker of a site: the rules that the first layout exports as `serviceWorker`, and what the router has for
//! them.

use std::collections::{BTreeMap, HashSet};

use rtc_swc::ast::{Expr, Lit, ObjectLit, Prop, PropName, PropOrSpread};

use crate::codes;
use crate::entries::EntryKind;
use crate::graph::{Graph, GraphDiagnostic};
use crate::router::{Export, File, GET, Router, Served, What, at_start, exports, line};
use crate::still::{value, wrong};

/// The module of `std/` with the handler.
pub(crate) const MODULE: &str = "rt:ui/worker";
/// The export of a layout with the rules.
pub(crate) const NAME: &str = "serviceWorker";
/// The layout of every page of a site.
const LAYOUT: &str = "src/routes/_layout.tsx";
/// The address of the worker: the browser gives it the pages of the folder that it is in. `std/ui/worker.ts` has it too.
const PATTERN: &str = "/sw.js";
/// What the router imports for it.
const HEAD: &str = "import { worker } from \"rt:ui/worker\";\n";
const NO_RULES: What<'static> = (codes::ROUTE_PAGE, "`serviceWorker` has no rules of a service worker");

/// What a browser keeps before anybody asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precache {
    /// The scripts, the styles and the fonts of the build.
    Assets,
    /// Those and its pages.
    Pages,
    /// Nothing.
    Nothing,
}

/// The rules of a service worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worker {
    /// What the browser keeps.
    pub precache: Precache,
    /// The path of the page that it shows without a network.
    pub offline: Option<String>,
}

impl Precache {
    fn of(text: &str) -> Option<Self> {
        match text {
            "assets" => Some(Self::Assets),
            "pages" => Some(Self::Pages),
            "none" => Some(Self::Nothing),
            _ => None,
        }
    }
}

impl Worker {
    /// The rules that `expr` writes; none when it does not write them with literals.
    fn read(expr: &Expr) -> Option<Self> {
        let Expr::Object(ObjectLit { props, .. }) = expr else {
            return match expr {
                Expr::TsConstAssertion(within) => Self::read(&within.expr),
                Expr::TsSatisfies(within) => Self::read(&within.expr),
                Expr::Paren(within) => Self::read(&within.expr),
                _ => None,
            };
        };
        let (mut precache, mut offline) = (None, None);
        for prop in props {
            let PropOrSpread::Prop(prop) = prop else { return None };
            let Prop::KeyValue(held) = prop.as_ref() else { return None };
            let (PropName::Ident(name), Expr::Lit(Lit::Str(text))) = (&held.key, held.value.as_ref()) else {
                return None;
            };
            let text = text.value.as_str()?;
            match &*name.sym {
                "precache" => precache = Some(Precache::of(text)?),
                "offline" => offline = Some(text.to_owned()),
                _ => return None,
            }
        }
        Some(Self { precache: precache?, offline })
    }

    /// The rules as the router gives them.
    fn written(&self) -> String {
        let precache = match self.precache {
            Precache::Assets => "assets",
            Precache::Pages => "pages",
            Precache::Nothing => "none",
        };
        let offline = self.offline.as_ref().map(|page| format!(", offline: {page:?}")).unwrap_or_default();
        format!("{{ precache: {precache:?}{offline} }}")
    }
}

/// Adds to `files` and to `served` the service worker of the site. What is wrong with it goes to `found`.
pub(crate) fn add(
    graph: &Graph,
    files: &mut Vec<File>,
    served: &mut Vec<Served<'_>>,
    found: &mut Vec<GraphDiagnostic>,
) -> Option<Worker> {
    let of_layouts = graph.entries.iter().copied().filter(|id| graph.modules[*id].entry == Some(EntryKind::Layout));
    let rules = of_layouts.filter_map(|module| {
        let mut all = BTreeMap::new();
        exports(graph, module, &mut all, &mut HashSet::new());
        Some((module, *all.get(NAME)?))
    });
    let mut worker = None;
    for (module, export) in rules {
        let mut refused = |message: &str| found.push(wrong(graph, export, codes::ROUTE_PAGE, message));
        if graph.modules[module].path != LAYOUT {
            refused("`serviceWorker` goes in `src/routes/_layout.tsx`: a site has one service worker");
            continue;
        }
        let Some(own) = value(graph, export).and_then(Worker::read) else {
            refused(
                "`serviceWorker` is written with literals, as `{ precache: \"assets\", offline: \"/offline\" }`, for the build to know it",
            );
            continue;
        };
        if let Some(page) = own.offline.as_ref().filter(|page| !is_made(files, served, page)) {
            refused(&format!(
                "the build makes no page `{page}` for `offline`: a page asks for it with `prerender = true`"
            ));
        }
        worker = Some((own, export));
    }
    let (worker, export) = worker?;
    if let Some(route) = served.iter().find(|route| route.host.is_none() && route.pattern == PATTERN) {
        let message = "the service worker of the site is at `/sw.js`".to_owned();
        found.push(at_start(graph, files[route.file].module, codes::ROUTE_PAGE, message));
        return None;
    }
    files.push(File::of_worker(export, worker.written()));
    served.push(Served { host: None, pattern: PATTERN, file: files.len() - 1 });
    Some(worker)
}

/// Whether the build makes the whole page at `path`.
fn is_made(files: &[File], served: &[Served<'_>], path: &str) -> bool {
    let route = served.iter().find(|route| route.host.is_none() && route.pattern == path);
    route.and_then(|route| files[route.file].still()).is_some_and(|still| !still.is_partial)
}

/// What the router imports when one of `files` is the worker.
pub(crate) fn head(files: &[File]) -> &'static str {
    if files.iter().any(|file| file.worker.is_some()) { HEAD } else { "" }
}

/// Writes the handler of the worker, the file `at`, with the rules `rules` of the layout.
pub(crate) fn write(router: &mut Router, at: usize, rules: &str, export: Export) {
    line(&mut router.text, format_args!("const {GET}${at} ="));
    router.named(&format!("  worker({rules})"), NO_RULES, export, None);
    router.text.push_str(";\n");
}
