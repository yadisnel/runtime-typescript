//! `rt jobs` (044 `contracts/api-jobs.md`): the runs that the scheduled jobs of the project have recorded.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::PathBuf;

use rt_json_core::{Value as Json, parse, to_string};
use rt_project::project::Project;
use rt_project::schema::DEFAULTS;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};

const STORAGE: &str = "jobs.storage";
/// The ends of the file of a job.
const RECORDS: &str = ".jsonl";
/// The runs that are shown.
const SHOWN: usize = 20;

/// Shows the runs of a job.
pub fn run(invocation: &Invocation) -> Output {
    let [action, name] = invocation.arguments.as_slice() else { return usage("it takes `history` and a job") };
    if action != "history" {
        return usage(&format!("there is no `{action}`"));
    }
    // The name is part of a path.
    if name.contains('/') {
        return usage(&format!("`{name}` is not the name of a job"));
    }
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    let path = folder(&project).join(format!("{name}{RECORDS}"));
    match fs::read_to_string(&path) {
        Ok(text) => Output::text(if invocation.has("--json") { json(&text) } else { table(&text) }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Output::error(&format!("the job `{name}` has no runs in `{}`", path.display()), exit::FAILURE)
        }
        Err(error) => Output::error(&format!("cannot read `{}`: {error}", path.display()), exit::ENVIRONMENT),
    }
}

fn usage(message: &str) -> Output {
    Output::usage(&UsageError { message: message.to_owned(), command: Some("jobs") })
}

/// The folder of the records, from the one of the project.
fn folder(project: &Project) -> PathBuf {
    let usual = DEFAULTS.iter().find(|(key, _)| *key == STORAGE).map_or("", |(_, value)| value.trim_matches('"'));
    let given = project.manifest.text(STORAGE);
    project.folder.join(if given.is_empty() { usual } else { given })
}

/// The last runs, the newest first. A line that the program did not end is left out.
fn last(text: &str) -> Vec<Json> {
    text.lines().rev().filter_map(|line| parse(line.as_bytes()).ok()).take(SHOWN).collect()
}

fn json(text: &str) -> String {
    to_string(&Json::Array(last(text))).unwrap_or_default() + "\n"
}

fn table(text: &str) -> String {
    let mut out = format!("{:<20}  {:<7}  {:>7}  {:>10}\n", "SCHEDULED", "RESULT", "ATTEMPT", "TIME");
    for run in last(text) {
        let text = |name: &str| run.get(name).and_then(Json::as_str).unwrap_or_default();
        let number = |name: &str| run.get(name).and_then(Json::as_i64).unwrap_or_default();
        let time = format!("{} ms", number("milliseconds"));
        let (scheduled, result, attempt) = (text("scheduledAt"), text("result"), number("attempt"));
        let _ = write!(out, "{scheduled:<20}  {result:<7}  {attempt:>7}  {time:>10}");
        // The message of an error may have several lines.
        if let Some(error) = text("error").lines().next() {
            let _ = write!(out, "  {error}");
        }
        out.push('\n');
    }
    out
}
