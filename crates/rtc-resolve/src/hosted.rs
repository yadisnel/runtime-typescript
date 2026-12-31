//! The application of a project for its tests: the text of a module that gives `testServer` the router of
//! `src/routes/`, or the default export of `src/main.ts`, and the exports of the `*.server.ts` files that may be server
//! functions. `rt test` writes it beside the program that it compiles.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use rtc_swc::ast::{Decl, Expr, ModuleDecl, ModuleItem, Pat, Stmt};
use rtc_swc::common::Span;

use crate::graph::{Graph, GraphDiagnostic};
use crate::router::{self, DEFAULT, exports, router};
use crate::routes::Route;
use crate::rules::Root;
use crate::slots::Slot;

/// The module that a program begins at.
const MAIN: &str = "src/main.ts";
/// What ends the name of a file with server functions.
const SERVER: &str = ".server.ts";
/// How many bytes of the hash of a function are in its name.
const NAME_BYTES: usize = 8;

const ROUTES_HEAD: &str = "import {
  called,
  type Candidate,
  type Ctx,
  type Host,
  host,
  type Place,
  type Route,
  routed,
  served,
  through,
} from \"rt:test/hosted\";
";
const ROUTES_END: &str = "host(
  (folder) => routed({ hosts: HOSTS, tree: served(TREE, FILES, folder), routes: ROUTES }, answer, within{refusals}),
  FUNCTIONS,
);
";
const MAIN_HEAD: &str = "import { type Candidate, host, whole } from \"rt:test/hosted\";
";
const MAIN_END: &str = "host((folder) => whole(application, folder), FUNCTIONS);
";

/// The text of the module for a project with the graph `graph` and the routes `routes`, whose layouts have `slots`; none
/// without an application.
/// `back` is the way from the folder of the module to that of the project, such as `../../`.
///
/// # Errors
///
/// The first thing that is wrong with the route files.
///
/// # Panics
///
/// When the text of the router has not the head or the end that `router` writes, which is a defect of rt.
pub fn hosted(
    graph: &Graph,
    (routes, slots): (&[Route], &[Slot]),
    back: &str,
) -> Result<Option<String>, GraphDiagnostic> {
    let (imports, functions) = functions(graph, back);
    if let Some(router) = router(graph, routes, slots) {
        if let Some(wrong) = router.diagnostics.into_iter().next() {
            return Err(wrong);
        }
        let body = router.text.strip_prefix(router::HEAD).expect("a router begins with its head");
        let ends = ["", ", REFUSALS"].map(|refusals| (router::HANDLE.replace("{refusals}", refusals), refusals));
        let ended = ends.iter().find_map(|(end, refusals)| Some((body.strip_suffix(end.as_str())?, *refusals)));
        let (body, refusals) = ended.expect("a router ends in what the server calls");
        // A project cannot name the modules of `rt:web/`.
        let mut body = body.replacen(" from \"rt:web/router\";", " from \"rt:test/hosted\";", 1);
        for (specifier, module) in &router.modules {
            let path = format!("{back}{}", graph.modules[*module].path);
            body = body.replacen(&format!(" from {specifier:?};"), &format!(" from {path:?};"), 1);
        }
        let files: Vec<String> = routes.iter().map(|route| format!("  {:?},\n", route.file)).collect();
        let files = files.concat();
        let end = ROUTES_END.replace("{refusals}", refusals);
        let text =
            format!("{ROUTES_HEAD}{imports}{body}\nconst FILES: readonly string[] = [\n{files}];\n{functions}{end}");
        return Ok(Some(text));
    }
    let main = graph.modules.iter().position(|module| module.root == Root::Project && module.path == MAIN);
    let serves = main.is_some_and(|main| names(graph, main).contains_key(DEFAULT));
    Ok(serves.then(|| {
        let path = format!("{back}{MAIN}");
        format!("{MAIN_HEAD}{imports}import application from {path:?};\n{functions}{MAIN_END}")
    }))
}

/// The values that a module exports, by their names, with the module and the place of each one.
fn names(graph: &Graph, module: usize) -> BTreeMap<String, (usize, Span)> {
    let mut found = BTreeMap::new();
    exports(graph, module, &mut found, &mut HashSet::new());
    found
}

/// The imports of what may be a server function, and the list of all of them. Only the types tell those that are, so the
/// program leaves out the others when it runs.
fn functions(graph: &Graph, back: &str) -> (String, String) {
    let (mut imports, mut list) = (String::new(), "\nconst FUNCTIONS: readonly Candidate[] = [\n".to_owned());
    let mut count = 0;
    for (at, module) in graph.modules.iter().enumerate() {
        if module.root != Root::Project || !module.path.ends_with(SERVER) {
            continue;
        }
        let from = format!("{back}{}", module.path);
        for (name, (declared, _)) in names(graph, at) {
            if !is_made(graph, declared, &name) {
                continue;
            }
            let label = label(&module.path, &name);
            let short = function_name(&module.path, &name);
            writeln!(imports, "import {{ {name} as F${count} }} from {from:?};").expect("a text takes a line");
            writeln!(list, "  {{ name: {short:?}, label: {label:?}, of: F${count} }},").expect("a text takes a line");
            count += 1;
        }
    }
    list.push_str("];\n\n");
    (imports, list)
}

fn label(path: &str, export: &str) -> String {
    format!("{path}#{export}")
}

/// The name that the export `export` of the file `path` has in its URL in the program of the tests.
#[must_use]
pub fn function_name(path: &str, export: &str) -> String {
    let hash = rt_blake3::hash(label(path, export).as_bytes());
    hash.iter().take(NAME_BYTES).fold(String::new(), |mut name, byte| {
        write!(name, "{byte:02x}").expect("a text takes a number");
        name
    })
}

/// Whether the constant `name` of a module is what a call gives, as every server function is.
fn is_made(graph: &Graph, module: usize, name: &str) -> bool {
    let Some(program) = &graph.modules[module].program else { return false };
    let declared = program.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => Some(&export.decl),
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some(decl),
        _ => None,
    });
    let constants = declared.filter_map(|decl| if let Decl::Var(var) = decl { Some(&var.decls) } else { None });
    constants.flatten().any(|constant| {
        let is_it = matches!(&constant.name, Pat::Ident(ident) if ident.id.sym == *name);
        is_it && matches!(constant.init.as_deref(), Some(Expr::Call(_)))
    })
}
