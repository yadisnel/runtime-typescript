//! The module that gives the application of a project to its tests.

use rtc_resolve::entries::EntryKind;
use rtc_resolve::graph::{Graph, build_with};
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::Root;
use rtc_swc::ast::{Decl, Expr, Lit, Module, ModuleItem, Stmt};
use rtc_syntax::parse::{FileKind, parse_file};

use crate::assets::{Assets, Making};
use crate::disk::Once;
use crate::pool::Threads;
use crate::project::{Project, ProjectError};

/// The folder of the modules that rt writes in a project, and the name of the one that has its application.
const WRITTEN: &str = ".rt/";
const APPLICATION: &str = "/application.tsx";
/// What the lines of the constants with the sheets of a page start with.
const STYLES: &str = "const STYLES$";
/// What a page without sheets has.
const NO_STYLES: &str = "{ hints: [], css: [], head: \"\", end: \"\" }";

/// The text of the module, for a folder from which `back` is the way to that of the project; none when the project has no
/// application.
///
/// # Errors
///
/// When a manifest is wrong, or a route file has nothing to call.
pub fn hosted(
    project: &Project,
    back: &str,
    threads: Threads,
    files: &(dyn SourceProvider + Sync),
) -> Result<Option<String>, ProjectError> {
    let (context, files) = (project.context()?, &Once::new(files));
    let mut roots = project.entries(files, &context);
    // The tests are the ones that use the application.
    roots.entries.retain(|entry| entry.kind != EntryKind::Test);
    let graph = build_with(files, &context, &roots, &threads);
    rtc_resolve::hosted::hosted(&graph, &roots, back)
        .map_err(|wrong| ProjectError::Missing(format!("{}: {}", wrong.module, wrong.message)))
}

/// Whether the module `path` of a project is the one that gives its application to the tests.
pub(crate) fn is_application(path: &str) -> bool {
    path.starts_with(WRITTEN) && path.ends_with(APPLICATION)
}

/// Gives the pages of the module that [`hosted`] wrote, when the program has it, the style sheets that the router of the
/// server gives them. `text_of` has the text of each module.
pub(crate) fn dress<'t>(
    graph: &mut Graph,
    text_of: impl FnOnce(usize) -> &'t mut String,
    assets: &Assets,
    making: Making<'_>,
) {
    let is_own = |id: &usize| graph.modules[*id].root == Root::Project && is_application(&graph.modules[*id].path);
    let Some(id) = (0..graph.modules.len()).find(is_own) else { return };
    let text = text_of(id);
    *text = dressed(graph, text, assets, making);
    graph.modules[id].program = parse_file(text.as_bytes(), FileKind::Tsx).program;
}

/// `text` with the style sheets in the place of the modules of each page.
fn dressed(graph: &Graph, text: &str, assets: &Assets, making: Making<'_>) -> String {
    let styles = assets.styles_of(graph, making);
    let of_page = |line: &str| {
        let found = styles.as_ref().and_then(|styles| styles.of(&modules_of(graph, line)));
        found.unwrap_or_else(|| NO_STYLES.to_owned())
    };
    let lines = text.lines().map(|line| match line.split_once(" = ").filter(|_| line.starts_with(STYLES)) {
        Some((name, _)) => format!("{name} = {};\n", of_page(line)),
        None => format!("{line}\n"),
    });
    lines.collect()
}

/// The modules of the project that `line`, the constant of a page, names.
fn modules_of(graph: &Graph, line: &str) -> Vec<usize> {
    let Some(Module { body, .. }) = parse_file(line.as_bytes(), FileKind::Ts).program else { return Vec::new() };
    let constants = body.iter().filter_map(|item| match item {
        ModuleItem::Stmt(Stmt::Decl(Decl::Var(var))) => Some(&var.decls),
        _ => None,
    });
    let lists = constants.flatten().filter_map(|constant| match constant.init.as_deref() {
        Some(Expr::Array(list)) => Some(&list.elems),
        _ => None,
    });
    let paths = lists.flatten().flatten().filter_map(|path| match path.expr.as_ref() {
        Expr::Lit(Lit::Str(path)) => Some(path.value.to_string_lossy()),
        _ => None,
    });
    let place = |path: &str| graph.modules.iter().position(|one| one.root == Root::Project && one.path == path);
    paths.filter_map(|path| place(&path)).collect()
}
