//! The application of a project for its tests: the text of a module that gives `testServer` the router of
//! `src/routes/`, or the default export of `src/main.ts`. `rt test` writes it beside the program that it compiles. It
//! brings the `*.server.ts` files to that program, and the checker puts their functions before the application. The
//! style sheets of the pages have no address yet, so in the place of those of a page goes the list of its modules.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use rtc_swc::common::Span;

use crate::entries::Entries;
use crate::graph::{Graph, GraphDiagnostic};
use crate::router::{self, DEFAULT, Given, exports, styled_router};
use crate::rules::Root;

/// The module that a program begins at.
const MAIN: &str = "src/main.ts";
/// What ends the name of a file with server functions.
const SERVER: &str = ".server.ts";

const ROUTES_HEAD: &str = "import {
  called,
  type Ctx,
  type Host,
  type Place,
  type Route,
  routed,
  served,
  through,
} from \"rt:test/hosted\";
import { host } from \"rt:test/host\";
";
const ROUTES_END: &str = "
host((folder) => routed({ hosts: HOSTS, tree: served(TREE, FILES, folder), routes: ROUTES }, answer, within{refusals}));
";
const MAIN_HEAD: &str = "import { whole } from \"rt:test/hosted\";
import { host } from \"rt:test/host\";
";
const MAIN_END: &str = "
host((folder) => whole(application, folder));
";

/// The text of the module for a project with the graph `graph` and the entry points `entries`; none without an application.
/// `back` is the way from the folder of the module to that of the project, such as `../../`.
///
/// # Errors
///
/// The first thing that is wrong with the route files.
///
/// # Panics
///
/// When the text of the router has not the head or the end that `router` writes, which is a defect of rt.
pub fn hosted(graph: &Graph, entries: &Entries, back: &str) -> Result<Option<String>, GraphDiagnostic> {
    let imports = server_files(graph, back);
    let given = Given { styles: &|modules| Some(of_modules(graph, modules)), site: "", is_static: false };
    if let Some(router) = styled_router(graph, entries, given) {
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
        let files: Vec<String> = entries.routes.iter().map(|route| format!("  {:?},\n", route.file)).collect();
        let files = files.concat();
        let end = ROUTES_END.replace("{refusals}", refusals);
        return Ok(Some(format!("{ROUTES_HEAD}{imports}{body}\nconst FILES: readonly string[] = [\n{files}];\n{end}")));
    }
    let main = graph.modules.iter().position(|module| module.root == Root::Project && module.path == MAIN);
    let serves = main.is_some_and(|main| names(graph, main).contains_key(DEFAULT));
    Ok(serves.then(|| {
        let path = format!("{back}{MAIN}");
        format!("{MAIN_HEAD}{imports}import application from {path:?};\n{MAIN_END}")
    }))
}

/// What stands for the style sheets of a page until the program of the tests has their files: the modules of the page.
fn of_modules(graph: &Graph, modules: &[usize]) -> String {
    format!("{:?}", modules.iter().map(|module| graph.modules[*module].path.as_str()).collect::<Vec<_>>())
}

/// The values that a module exports, by their names, with the module and the place of each one.
fn names(graph: &Graph, module: usize) -> BTreeMap<String, (usize, Span)> {
    let mut found = BTreeMap::new();
    exports(graph, module, &mut found, &mut HashSet::new());
    found
}

/// The imports of the files with server functions, which the program has whether a route uses them or not.
fn server_files(graph: &Graph, back: &str) -> String {
    let own = graph.modules.iter().filter(|module| module.root == Root::Project && module.path.ends_with(SERVER));
    own.fold(String::new(), |mut imports, module| {
        let from = format!("{back}{}", module.path);
        writeln!(imports, "import {from:?};").expect("a text takes a line");
        imports
    })
}
