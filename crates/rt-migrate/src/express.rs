//! The conversion of an Express project. Each route goes to its file of `src/routes/`, which calls the function that its
//! handler becomes in the file where it was; each middleware goes to the `middleware.ts` of its folder.

pub mod handler;
mod modules;
mod paths;
mod plan;

use std::collections::HashSet;

use crate::data;
use crate::edits::range;
use crate::packages;
use crate::place::{import_lines, moved, specifier};
use crate::report::Report;
use crate::source::{Read, read, words};
use crate::tidy::{does_something, is_empty, tidy, unused_imports};
use crate::{File, Migrated};
use modules::{Facts, declared, facts};
use plan::{Plan, RESPONSE, Route, Steps};

const HTTP: &str = "rt:http";
const MAIN: &str = "src/main.ts";

/// Converts the TypeScript files of an Express project, by their paths from its root.
#[must_use]
pub fn migrate(files: &[File]) -> Migrated {
    data::through(files, None, routed)
}

/// Converts the routes of a project.
fn routed(files: &[File]) -> Migrated {
    let modules: Vec<Read<'_>> = files.iter().filter_map(read).collect();
    let facts = facts(&modules);
    let mut plan = Plan::new(&modules, &facts);
    plan.report = Report::of(files);
    plan.read();
    let texts = changed(&modules, &facts, &mut plan);
    let needed = needed(&texts, &facts);
    let ports = &plan.ports;
    let tidied = texts.into_iter().enumerate().map(|(at, file)| {
        let routers = facts[at].routers.keys().filter(|name| !needed.contains(&(at, (*name).clone())));
        let own_ports = ports.iter().filter(|(file, _)| *file == at).map(|(_, name)| name);
        let spare = routers.chain(own_ports).cloned().collect();
        let original = File { path: modules[at].path.to_owned(), text: modules[at].text.to_owned() };
        let File { path, text } = tidy(file, &spare, &unused_imports(&original));
        File { path, text: text.replace(RESPONSE, "Response") }
    });
    let mut out: Vec<File> = tidied.filter(|file| !is_empty(file)).collect();
    // The routes start the program, and nothing else would run what a file does when it starts.
    let starts = |at: usize| !facts[at].apps.is_empty() || ports.iter().any(|(file, _)| *file == at);
    let started: HashSet<&str> = (0..facts.len()).filter(|at| starts(*at)).map(|at| facts[at].place.as_str()).collect();
    let started = out.iter().filter(|file| started.contains(file.path.as_str()) && does_something(file));
    let main: Vec<String> = started.map(|file| format!("import \"{}\";\n", specifier(MAIN, &file.path))).collect();
    if !main.is_empty() && !out.iter().any(|file| file.path == MAIN) {
        out.push(File { path: MAIN.to_owned(), text: main.concat() });
    }
    let Plan { routes, steps, port, mut report, .. } = plan;
    out.extend(routes.into_iter().map(|(path, route)| route_file(path, route)));
    out.extend(steps.into_iter().filter(|(_, own)| !own.steps.is_empty()).map(|(path, own)| step_file(path, own)));
    let broken = files.iter().filter(|file| !modules.iter().any(|module| module.path == file.path));
    for file in broken {
        report.left_whole((&file.path, &file.text), "it has a syntax error");
        out.push(file.clone());
    }
    out.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    packages::list(&out, &mut report);
    let assets = facts.iter().flat_map(|own| &own.assets);
    let copies = assets.map(|(_, path)| (path.clone(), moved(path))).collect();
    Migrated { files: out, port, copies, database: None, report }
}

/// The files with their changes made and their imports at their new places.
fn changed(modules: &[Read<'_>], facts: &[Facts<'_>], plan: &mut Plan<'_>) -> Vec<File> {
    let mut out = Vec::new();
    for (at, module) in modules.iter().enumerate() {
        for (place, file) in &facts[at].specifiers {
            let to = specifier(&facts[at].place, &facts[*file].place);
            plan.edits[at].replace(place.clone(), format!("\"{to}\""));
        }
        for (place, file) in &facts[at].assets {
            plan.edits[at].replace(place.clone(), format!("\"{}\"", specifier(&facts[at].place, &moved(file))));
        }
        let made = plan.edits[at].made(module.text, 0..module.text.len());
        let text = made.unwrap_or_else(|| {
            plan.report.left_whole((module.path, module.text), "two changes are at the same place");
            module.text.to_owned()
        });
        let ctx = if plan.with_ctx.contains(&at) { with_ctx(&text, module) } else { text };
        out.push(File { path: facts[at].place.clone(), text: ctx });
    }
    out
}

/// `text` with the import of the type of its handlers, before its first statement.
fn with_ctx(text: &str, module: &Read<'_>) -> String {
    let start = module.ast.body.first().map_or(0, |item| range(item).start);
    // What goes before the first statement, comments and all, does not change.
    let (before, rest) = text.split_at_checked(start).unwrap_or(("", text));
    format!("{before}import type {{ Ctx }} from \"{HTTP}\";\n{rest}")
}

/// The names of each module that another one still uses.
fn needed(texts: &[File], facts: &[Facts<'_>]) -> HashSet<(usize, String)> {
    let mut out = HashSet::new();
    for (at, file) in texts.iter().enumerate() {
        let Some(read) = read(file) else { continue };
        let words = words(read.text, &read.ast, &read.comments);
        let used = facts[at].imports.keys().filter(|name| words.get(*name).is_some_and(|count| *count > 1));
        out.extend(used.map(|name| declared(facts, at, name)));
    }
    out
}

fn route_file(path: String, route: Route) -> File {
    let methods: Vec<String> = route.methods.into_values().collect();
    let imports = import_lines(&route.imports);
    let text = format!("import type {{ Ctx }} from \"{HTTP}\";\n{imports}\n{}\n", methods.join("\n\n"));
    File { path, text }
}

fn step_file(path: String, Steps { imports, steps }: Steps) -> File {
    let list = if let [step] = steps.as_slice() { step.clone() } else { format!("[{}]", steps.join(", ")) };
    File { path, text: format!("{}\nexport default {list};\n", import_lines(&imports)) }
}
