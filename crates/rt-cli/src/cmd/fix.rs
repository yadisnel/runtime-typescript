//! `rt fix`: the rewrites of the diagnostics made in the files (016 FR-009, `contracts/rewrites.md`).

use rt_project::fix::{Check, Fixed};
use rt_project::pool::{Threads, deep};
use rtc_diag::Report;

use crate::args::Invocation;
use crate::cmd::check::{printed, without_project};
use crate::cmd::members::{Member, members};
use crate::commands::{Output, exit};

/// How the codes of the rules start.
const RULES: &str = "lint::";

/// Makes the rewrites of the project and prints what is left.
pub fn run(invocation: &Invocation) -> Output {
    match members(invocation) {
        Ok(members) => all(invocation, members, &Shown { rules: false, deny_warnings: false }),
        Err(error) => without_project(invocation, error),
    }
}

/// Makes the rewrites of several projects, one after another. A machine reads the report of one.
pub(super) fn all(invocation: &Invocation, members: Vec<Member>, shown: &Shown) -> Output {
    let mut output = Output::default();
    let several = members.len() > 1;
    for member in members {
        let name = member.project.manifest.text("package.name").to_owned();
        let one = made(invocation, member, shown);
        output.out.push_str(&one.out);
        if several && !invocation.has("--quiet") {
            output.err.extend([name.as_str(), ": "]);
        }
        output.err.push_str(&one.err);
        output.code = output.code.max(one.code);
    }
    output
}

/// What a command prints of what is left.
pub(super) struct Shown {
    /// Whether the findings of the rules are printed: `rt fix` leaves them to `rt lint`.
    pub rules: bool,
    /// Whether a warning makes the command fail.
    pub deny_warnings: bool,
}

/// Makes the rewrites of a project and prints what is left.
fn made(invocation: &Invocation, member: Member, shown: &Shown) -> Output {
    let check = Check::new(member.project, member.paths, Threads::of(invocation.value("--jobs")));
    let fixed = match deep(|| check.fixed()) {
        Ok(fixed) => fixed,
        Err(error) => return without_project(invocation, error),
    };
    if let Err(why) = fixed.write(&check.project) {
        return Output::error(&why, exit::ENVIRONMENT);
    }
    let Fixed { files, made, linted } = fixed;
    let mut found = linted.findings();
    found.retain(|d| shown.rules || !d.code.starts_with(RULES));
    let report = Report::new(found);
    let mut output = printed(invocation, &report, &linted.analysis.sources);
    if report.fails(shown.deny_warnings) {
        output.code = exit::FAILURE;
    }
    if !invocation.has("--quiet") {
        output.err.push_str(&summary(made, files.0.len()));
    }
    output
}

fn summary(made: usize, files: usize) -> String {
    let counted = |n: usize, noun: &str| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
    match made {
        0 => "there is nothing to rewrite\n".to_owned(),
        _ => format!("made {} in {}\n", counted(made, "rewrite"), counted(files, "file")),
    }
}
