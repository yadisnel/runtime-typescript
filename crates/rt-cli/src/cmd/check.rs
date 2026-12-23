//! `rt check`: parsing, the module graph, the types and the strict rules, without generating code.

use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_project::analysis::{Analysis, analyse};
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError, toolchain};
use rt_project::templates::{RT_ENV, RT_ENV_FILE};
use rt_project::types::{self, TYPES};
use rtc_diag::{Report, Severity, Source, json, sarif, terminal};

use crate::args::{Color, Invocation};
use crate::cmd::project;
use crate::commands::{Output, exit};
use crate::watch;

/// Checks the project and prints what it finds, once or after each change.
pub fn run(invocation: &Invocation) -> Output {
    if invocation.has("--watch") { watch::repeat(invocation, || once(invocation)) } else { once(invocation) }
}

fn once(invocation: &Invocation) -> Output {
    let found = project(invocation).and_then(|project| {
        let threads = Threads::of(invocation.value("--jobs"));
        // A path is written from the folder the command runs in.
        let paths = paths(invocation);
        let (analysis, types) = deep(|| (analyse(&project, &paths, threads, &Disk), types_of(&project)));
        let (analysis, types) = (analysis?, types.map_err(|error| (TYPES, error)));
        let written = declarations(&project.folder).map_err(|error| (RT_ENV_FILE, error)).and(types);
        Ok((project.manifest.on("build.deny_warnings"), analysis, written))
    });
    match found {
        Ok((deny, analysis, written)) => {
            let mut output = checked(invocation, deny || invocation.has("--deny-warnings"), analysis);
            output.err.extend(written.err().map(|(name, error)| format!("warning: cannot write `{name}`: {error}\n")));
            output
        }
        Err(error) => without_project(invocation, error),
    }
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
fn types_of(project: &Project) -> io::Result<()> {
    if project.is_library() { Ok(()) } else { types::write(&project.folder, &toolchain().join("std")) }
}

/// Writes again the global declarations that another version of rt left (003 `contracts/api-rt-env.md`).
fn declarations(folder: &Path) -> io::Result<()> {
    let path = folder.join(RT_ENV_FILE);
    match fs::read(&path) {
        Ok(given) if given != RT_ENV.as_bytes() => fs::write(path, RT_ENV),
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// What a project that cannot be read prints: its configuration is wrong.
pub fn without_project(invocation: &Invocation, error: ProjectError) -> Output {
    match error {
        ProjectError::Missing(message) => {
            Output { err: format!("error: {message}\n"), code: exit::CONFIGURATION, ..Output::default() }
        }
        ProjectError::Wrong(report, sources) => {
            Output { code: exit::CONFIGURATION, ..printed(invocation, &report, &sources) }
        }
    }
}

fn checked(invocation: &Invocation, deny_warnings: bool, analysis: Analysis) -> Output {
    if invocation.has("--graph") {
        return Output::text(analysis.graph_text());
    }
    let quiet = invocation.has("--quiet");
    let modules = analysis.graph.modules.len();
    let Analysis { mut found, sources, .. } = analysis;
    found.retain(|d| !quiet || deny_warnings || d.severity == Severity::Error);
    let report = Report::new(found);
    let mut output = printed(invocation, &report, &sources);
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
            let summary = |name: &str| rtc_diag::Code::from_name(name).map_or("", rtc_diag::Code::summary).to_owned();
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
