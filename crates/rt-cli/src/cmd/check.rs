//! `rt check`: parsing, the module graph, the types and the strict rules, without generating code.

use std::io::IsTerminal as _;

use rtc_diag::{Report, Severity, Source, json, sarif, terminal};

use crate::analysis::{Analysis, analyse};
use crate::args::{Color, Invocation};
use crate::commands::{Output, exit};
use crate::pool::{Threads, deep};
use crate::project::{Project, ProjectError};

/// Checks the project and prints what it finds.
pub fn run(invocation: &Invocation) -> Output {
    let found = Project::find(invocation).and_then(|project| {
        let threads = Threads::of(invocation.value("--jobs"));
        let analysis = deep(|| analyse(&project, &invocation.arguments, threads))?;
        Ok((project.manifest.on("build.deny_warnings"), analysis))
    });
    match found {
        Ok((deny, analysis)) => checked(invocation, deny || invocation.has("--deny-warnings"), analysis),
        Err(error) => without_project(invocation, error),
    }
}

/// What a project that cannot be read prints: its configuration is wrong.
fn without_project(invocation: &Invocation, error: ProjectError) -> Output {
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
    let Analysis { mut found, sources, .. } = analysis;
    found.retain(|d| !quiet || deny_warnings || d.severity == Severity::Error);
    let report = Report::new(found);
    let mut output = printed(invocation, &report, &sources);
    if report.fails(deny_warnings) {
        output.code = exit::FAILURE;
    } else if report.warnings == 0 && !quiet {
        let noun = if sources.len() == 1 { "module" } else { "modules" };
        output.err = format!("checked {} {noun}: no errors\n", sources.len());
    }
    output
}

/// The report in the format of `--format`: text to standard error, and the formats a program reads to standard output.
fn printed(invocation: &Invocation, report: &Report, sources: &[Source]) -> Output {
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
        Color::Auto => terminal::colours(std::io::stderr().is_terminal(), std::env::var("NO_COLOR").ok().as_deref()),
    }
}
