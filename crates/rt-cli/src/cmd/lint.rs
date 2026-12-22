//! `rt lint`: what the compiler finds and what the rules find (063 FR-003, FR-004).

use rt_project::disk::Disk;
use rt_project::linted::linted;
use rt_project::pool::{Threads, deep};
use rtc_diag::{Report, Severity};

use crate::args::Invocation;
use crate::cmd::check::{paths, printed, without_project};
use crate::cmd::fix;
use crate::cmd::project;
use crate::commands::{Output, exit};

/// Looks for mistakes in the project; with `--fix`, makes first the rewrites they propose.
pub fn run(invocation: &Invocation) -> Output {
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    let deny_warnings = invocation.has("--deny-warnings") || project.manifest.on("build.deny_warnings");
    if invocation.has("--fix") {
        return fix::made(invocation, project, &fix::Shown { rules: true, deny_warnings });
    }
    let threads = Threads::of(invocation.value("--jobs"));
    let linted = match deep(|| linted(&project, &paths(invocation), threads, &Disk)) {
        Ok(linted) => linted,
        Err(error) => return without_project(invocation, error),
    };
    let quiet = invocation.has("--quiet");
    let mut found = linted.findings();
    found.retain(|d| !quiet || deny_warnings || d.severity == Severity::Error);
    let report = Report::new(found);
    let mut output = printed(invocation, &report, &linted.analysis.sources);
    if report.fails(deny_warnings) {
        output.code = exit::FAILURE;
    } else if report.warnings == 0 && !quiet {
        let modules = linted.modules();
        let noun = if modules == 1 { "module" } else { "modules" };
        output.err = format!("linted {modules} {noun}: nothing found\n");
    }
    output
}
