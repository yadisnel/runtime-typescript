//! `rt check`: parsing, the module graph, the types and the strict rules, without generating code.

use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_project::analysis::{Packages, analyse, packages};
use rt_project::disk::Disk;
use rt_project::links;
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError, toolchain};
use rt_project::seo;
use rt_project::templates::{RT_ENV, RT_ENV_FILE};
use rt_project::types::{self, TYPES};
use rtc_diag::{Code, Report, Source, json, sarif, terminal};
use rtc_resolve::glob::matches;
use rtc_resolve::rules::Root;

use crate::args::{Color, Invocation, UsageError};
use crate::cmd::check_security;
use crate::cmd::members::{Member, Merged, members};
use crate::commands::{Output, exit};
use crate::crates;
use crate::watch;

/// The option that compares the pages of the site.
const SEO: &str = "--seo";

/// Checks the project and prints what it finds, once or after each change.
pub fn run(invocation: &Invocation) -> Output {
    if invocation.has("--watch") { watch::repeat(invocation, || once(invocation)) } else { once(invocation) }
}

/// What the command line asks for that does not go with `--seo`.
fn against_seo(invocation: &Invocation) -> Option<Output> {
    let other = ["--boundaries", "--security"].into_iter().find(|name| invocation.has(name));
    let message = match other {
        _ if !invocation.has(SEO) => return None,
        Some(other) => format!("`{SEO}` does not go with `{other}`"),
        None if invocation.arguments.is_empty() => return None,
        None => format!("`{SEO}` looks at all the pages, so it takes no paths"),
    };
    Some(Output::usage(&UsageError { message, command: Some("check") }))
}

fn once(invocation: &Invocation) -> Output {
    if let Some(wrong) = against_seo(invocation) {
        return wrong;
    }
    let result = members(invocation).and_then(|members| {
        if let Some(file) = invocation.value("--explain") {
            return Ok(layer(invocation, &members, file));
        }
        if invocation.has("--security") {
            return check_security::listed(invocation, &members);
        }
        if invocation.has("--boundaries") { imports(invocation, &members) } else { whole(invocation, &members) }
    });
    result.unwrap_or_else(|error| without_project(invocation, error))
}

/// Whether the warnings of a project make the command fail.
fn denies(invocation: &Invocation, members: &[Member]) -> bool {
    invocation.has("--deny-warnings") || members.iter().any(|member| member.project.manifest.on("build.deny_warnings"))
}

/// Checks the projects, and writes the declarations that their editors read.
pub(super) fn whole(invocation: &Invocation, members: &[Member]) -> Result<Output, ProjectError> {
    let threads = Threads::of(invocation.value("--jobs"));
    let (mut merged, mut modules, mut graphs) = (Merged::of(members), 0, String::new());
    for member in members {
        // A path is written from the folder the command runs in.
        let analysis = deep(|| analyse(&member.project, &member.paths, threads, &Disk))?;
        // With paths, the errors of the other modules are not told, so those are not in the count either.
        let graph = &analysis.graph;
        modules += if member.paths.is_empty() { graph.modules.len() } else { graph.entries.len() };
        if invocation.has("--graph") {
            graphs.extend(member.path.iter().map(|path| format!("# {path}\n")));
            graphs.push_str(&analysis.graph_text());
        }
        let of_pages =
            if invocation.has(SEO) { deep(|| seo::findings(&member.project, &analysis, &Disk))? } else { Vec::new() };
        merged.add(member, [analysis.found, of_pages].concat(), analysis.sources);
        let (found, sources) = crates::warnings(&member.project)?;
        merged.add(member, found, sources);
    }
    let written = members.first().map_or(Ok(()), |member| written(&member.project));
    let mut output = if invocation.has("--graph") {
        Output::text(graphs)
    } else {
        told(invocation, denies(invocation, members), merged, modules)
    };
    output.err.extend(written.err().map(|(name, error)| format!("warning: cannot write `{name}`: {error}\n")));
    Ok(output)
}

/// Writes what the editors read of rt, where the lock is.
fn written(project: &Project) -> Result<(), (&'static str, io::Error)> {
    let root = project.root();
    declarations(&root).map_err(|error| (RT_ENV_FILE, error))?;
    deep(|| types_of(project, &root)).map_err(|error| (TYPES, error))
}

/// `--boundaries`: only what the modules import.
fn imports(invocation: &Invocation, members: &[Member]) -> Result<Output, ProjectError> {
    let threads = Threads::of(invocation.value("--jobs"));
    let (mut merged, mut modules) = (Merged::of(members), 0);
    for member in members {
        let Packages { found, sources, graph, .. } = deep(|| packages(&member.project, threads, &Disk))?;
        modules += graph.modules.len();
        merged.add(member, found, sources);
    }
    Ok(told(invocation, denies(invocation, members), merged, modules))
}

/// `--boundaries --explain <file>`: the layer of a file and its rules.
fn layer(invocation: &Invocation, members: &[Member], file: &str) -> Output {
    if !invocation.has("--boundaries") {
        let message = "`--explain` goes with `--boundaries`".to_owned();
        return Output::usage(&UsageError { message, command: Some("check") });
    }
    let real = in_folder(invocation, file).canonicalize().unwrap_or_default();
    let holders = members.iter().filter(|member| real.starts_with(&member.project.folder));
    let Some(member) = holders.max_by_key(|member| member.project.folder.components().count()) else {
        return Output::error(&format!("`{file}` is no file of the project"), exit::USAGE);
    };
    let path = real.strip_prefix(&member.project.folder).unwrap_or(&real).to_string_lossy().into_owned();
    let boundaries = match member.project.boundaries() {
        Ok(boundaries) => boundaries,
        Err(error) => return without_project(invocation, error),
    };
    let package = boundaries.packages.get(&Root::Project).cloned().unwrap_or_default();
    let Some(layer) = package.layer(&path) else {
        return Output::text(format!("`{path}` is in no layer\n"));
    };
    let rules = package.rules.iter().filter(|rule| matches(&rule.from, &layer.name));
    let first = format!("`{path}` is in the layer `{}`, whose files are `{}`", layer.name, layer.path);
    let lines = [first].into_iter().chain(rules.map(|rule| format!("  {}", rule.note())));
    Output::text(lines.collect::<Vec<_>>().join("\n") + "\n")
}

/// The paths of the command line.
pub(super) fn paths(invocation: &Invocation) -> Vec<PathBuf> {
    invocation.arguments.iter().map(|path| in_folder(invocation, path)).collect()
}

/// A path of the command line, with the shortest form when the command runs in the current folder.
pub(super) fn in_folder(invocation: &Invocation, path: &str) -> PathBuf {
    invocation.value("-C").map_or(PathBuf::from(path), |folder| Path::new(folder).join(path))
}

/// Writes the declarations of the library for the editors and the official compiler. The library itself has its modules.
fn types_of(project: &Project, root: &Path) -> io::Result<()> {
    if project.is_library() {
        return Ok(());
    }
    // What is wrong with the manifest of a dependency is said by the check.
    let routes = links::of(project, &Disk).unwrap_or_default();
    types::write(root, &toolchain().join("std"), routes.as_deref())
}

/// Writes again the global declarations that another version of rt left (`contracts/api-rt-env.md`).
fn declarations(folder: &Path) -> io::Result<()> {
    let path = folder.join(RT_ENV_FILE);
    match fs::read(&path) {
        Ok(given) if given != RT_ENV.as_bytes() => fs::write(path, RT_ENV),
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The exit code of a project that cannot be read: a registry or a repository that does not answer is of the machine, a
/// dependency or a crate that is wrong is a failure, and the rest is its configuration.
fn code_of(report: &Report) -> u8 {
    let all = |start: &str| report.diagnostics.iter().all(|d| d.code.starts_with(start));
    if all(Code::DepSource.name()) {
        exit::ENVIRONMENT
    } else if all("dep::") || all("ffi::") {
        exit::FAILURE
    } else {
        exit::CONFIGURATION
    }
}

/// What a project that cannot be read prints.
pub fn without_project(invocation: &Invocation, error: ProjectError) -> Output {
    match error {
        ProjectError::Missing(message) => {
            Output { err: format!("error: {message}\n"), code: exit::CONFIGURATION, ..Output::default() }
        }
        ProjectError::Wrong(report, sources) => {
            Output { code: code_of(&report), ..printed(invocation, &report, &sources) }
        }
    }
}

fn told(invocation: &Invocation, deny_warnings: bool, mut merged: Merged, modules: usize) -> Output {
    let quiet = invocation.has("--quiet");
    let report = merged.report(quiet && !deny_warnings);
    let mut output = printed(invocation, &report, &merged.sources);
    if report.fails(deny_warnings) {
        output.code = exit::FAILURE;
    } else if report.warnings == 0 && !quiet {
        let noun = if modules == 1 { "module" } else { "modules" };
        output.err = format!("checked {modules} {noun}: no errors\n");
    }
    output
}

/// The report in the format of `--format`: text to standard error, and the formats a program reads to standard output.
pub(super) fn printed(invocation: &Invocation, report: &Report, sources: &[Source]) -> Output {
    match invocation.value("--format") {
        Some("json") => Output::text(json::render(report, sources)),
        Some("sarif") => {
            let summary = |name: &str| Code::from_name(name).map_or("", Code::summary).to_owned();
            Output::text(sarif::render(report, sources, env!("CARGO_PKG_VERSION"), &summary))
        }
        _ => Output { err: terminal::render(report, sources, colour(invocation.color())), ..Output::default() },
    }
}

fn colour(asked: Color) -> bool {
    match asked {
        Color::Always => true,
        Color::Never => false,
        Color::Auto => terminal::colours(io::stderr().is_terminal(), std::env::var("NO_COLOR").ok().as_deref()),
    }
}
