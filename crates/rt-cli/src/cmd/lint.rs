//! `rt lint`: what the compiler finds and what the rules find (063 FR-003, FR-004).

use rt_project::disk::Disk;
use rt_project::linted::linted;
use rt_project::pool::{Threads, deep};

use crate::args::Invocation;
use crate::cmd::check::{printed, without_project};
use crate::cmd::fix;
use crate::cmd::members::{Member, Merged, members};
use crate::commands::{Output, exit};

/// Looks for mistakes in the project; with `--fix`, makes first the rewrites they propose.
pub fn run(invocation: &Invocation) -> Output {
    let members = match members(invocation) {
        Ok(members) => members,
        Err(error) => return without_project(invocation, error),
    };
    let is_strict = |member: &Member| member.project.manifest.on("build.deny_warnings");
    let deny_warnings = invocation.has("--deny-warnings") || members.iter().any(is_strict);
    if invocation.has("--fix") {
        return fix::all(invocation, members, &fix::Shown { rules: true, deny_warnings });
    }
    let threads = Threads::of(invocation.value("--jobs"));
    let (mut merged, mut modules) = (Merged::of(&members), 0);
    for member in &members {
        let linted = match deep(|| linted(&member.project, &member.paths, threads, &Disk)) {
            Ok(linted) => linted,
            Err(error) => return without_project(invocation, error),
        };
        modules += linted.modules();
        merged.add(member, linted.findings(), linted.analysis.sources);
    }
    let quiet = invocation.has("--quiet");
    let report = merged.report(quiet && !deny_warnings);
    let mut output = printed(invocation, &report, &merged.sources);
    if report.fails(deny_warnings) {
        output.code = exit::FAILURE;
    } else if report.warnings == 0 && !quiet {
        let noun = if modules == 1 { "module" } else { "modules" };
        output.err = format!("linted {modules} {noun}: nothing found\n");
    }
    output
}
