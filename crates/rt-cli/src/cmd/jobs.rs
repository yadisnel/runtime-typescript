//! `rt jobs` (044 `contracts/api-jobs.md`): the scheduled jobs of the process that runs in the folder of the project, and
//! the runs that they have recorded.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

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

/// The folder of the sockets of the processes that run the jobs, in that of the records.
const SOCKETS: &str = "run";
const LOCAL: &str = "local";

/// What the command does.
#[derive(Clone, Copy)]
enum Action<'a> {
    List,
    Run(&'a str),
    History(&'a str),
}

/// Lists the jobs, runs one or shows its runs.
pub fn run(invocation: &Invocation) -> Output {
    let action = match invocation.arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["list"] => Action::List,
        ["run", name] => Action::Run(name),
        ["history", name] => Action::History(name),
        _ => return usage("it takes `list`, or `run` or `history` with a job"),
    };
    if let Action::Run(name) | Action::History(name) = action
        && !is_name(name)
    {
        return usage(&format!("`{name}` is not the name of a job"));
    }
    let project = match project(invocation) {
        Ok(project) => project,
        Err(error) => return without_project(invocation, error),
    };
    let folder = folder(&project);
    let is_json = invocation.has("--json");
    let leader = project.manifest.text("jobs.leader");
    match action {
        Action::History(name) if leader.is_empty() || leader == LOCAL => recorded(&folder, name, is_json),
        Action::History(name) => shown(&folder, &format!("history {name}"), is_json, table),
        Action::Run(name) => shown(&folder, &format!("run {name}"), is_json, table),
        Action::List => shown(&folder, "list", is_json, jobs),
    }
}

/// Whether `name` can be that of a job: it is part of a path, and of a question of one line.
fn is_name(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) && !name.starts_with(['.', '_', '-'])
}

/// The runs in the file of a job.
fn recorded(folder: &Path, name: &str, is_json: bool) -> Output {
    let path = folder.join(format!("{name}{RECORDS}"));
    match fs::read_to_string(&path) {
        Ok(text) => Output::text(written(&Json::Array(last(&text)), is_json, table)),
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

/// What the process that runs answers to `question`, as JSON or as `text` makes of it.
fn shown(folder: &Path, question: &str, is_json: bool, text: fn(&Json) -> String) -> Output {
    let answer = match ask(&folder.join(SOCKETS), question) {
        Ok(Some(answer)) => answer,
        Ok(None) => {
            let message = format!("no process with jobs runs in `{}`", folder.display());
            return Output::error(&message, exit::FAILURE);
        }
        Err(error) => return Output::error(&format!("the process does not answer: {error}"), exit::ENVIRONMENT),
    };
    if let Some(error) = answer.get("error").filter(|_| answer.get("result").is_none()) {
        return Output::error(error.as_str().unwrap_or_default(), exit::FAILURE);
    }
    let has_failed = answer.get("result").and_then(Json::as_str) == Some("failed");
    let output = Output::text(written(&answer, is_json, text));
    if has_failed { Output { code: exit::FAILURE, ..output } } else { output }
}

/// Asks the first process that takes a connection. Those that ended may have left their sockets.
fn ask(folder: &Path, question: &str) -> io::Result<Option<Json>> {
    // The path of a socket has about a hundred bytes at most, and the one from here is shorter.
    let here = std::env::current_dir().ok();
    let folder = here.as_deref().and_then(|here| folder.strip_prefix(here).ok()).unwrap_or(folder);
    let Ok(sockets) = fs::read_dir(folder) else { return Ok(None) };
    let Some(mut stream) = sockets.flatten().find_map(|socket| UnixStream::connect(socket.path()).ok()) else {
        return Ok(None);
    };
    stream.write_all(format!("{question}\n").as_bytes())?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer)?;
    parse(&answer).map(Some).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

fn written(answer: &Json, is_json: bool, text: fn(&Json) -> String) -> String {
    if is_json { to_string(answer).unwrap_or_default() + "\n" } else { text(answer) }
}

fn text_of<'a>(value: &'a Json, name: &str) -> &'a str {
    value.get(name).and_then(Json::as_str).unwrap_or_default()
}

/// The jobs, with their next run and the result of the last one.
fn jobs(all: &Json) -> String {
    let all = all.as_array().unwrap_or_default();
    let width = all.iter().map(|job| text_of(job, "name").len()).max().unwrap_or(0).max("NAME".len());
    let mut out = format!("{:<width$}  {:<20}  {:<7}  {}\n", "NAME", "NEXT", "LAST", "SCHEDULE");
    for job in all {
        let last = job.get("last").map_or("", |last| text_of(last, "result"));
        let next = Some(text_of(job, "next")).filter(|next| !next.is_empty()).unwrap_or("-");
        let last = if last.is_empty() { "-" } else { last };
        let (name, cron, zone) = (text_of(job, "name"), text_of(job, "cron"), text_of(job, "timezone"));
        let _ = writeln!(out, "{name:<width$}  {next:<20}  {last:<7}  {cron} {zone}");
    }
    out
}

/// The runs of a job, or one of them.
fn table(runs: &Json) -> String {
    let mut out = format!("{:<20}  {:<7}  {:>7}  {:>10}\n", "SCHEDULED", "RESULT", "ATTEMPT", "TIME");
    for run in runs.as_array().unwrap_or(std::slice::from_ref(runs)) {
        let number = |name: &str| run.get(name).and_then(Json::as_i64).unwrap_or_default();
        let time = format!("{} ms", number("milliseconds"));
        let (scheduled, result, attempt) = (text_of(run, "scheduledAt"), text_of(run, "result"), number("attempt"));
        let _ = write!(out, "{scheduled:<20}  {result:<7}  {attempt:>7}  {time:>10}");
        // The message of an error may have several lines.
        if let Some(error) = text_of(run, "error").lines().next() {
            let _ = write!(out, "  {error}");
        }
        out.push('\n');
    }
    out
}
