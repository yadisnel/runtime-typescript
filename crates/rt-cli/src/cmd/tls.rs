//! `rt tls status` (032 `contracts/api-acme.md`): the certificate of the server of a project, also when it is stopped.

use std::path::{Path, PathBuf};

use rt_project::{project::Project, settings};
use rt_std_http::date;
use rt_std_http::https::status::Status;
use rt_std_http::https::{Https, Source, now};

use crate::args::{Invocation, UsageError};
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};

const DAY: i64 = 86_400;

/// Prints how the certificate is.
pub fn run(invocation: &Invocation) -> Output {
    if invocation.arguments != ["status"] {
        let message = "`rt tls` does one thing: `rt tls status`".to_owned();
        return Output::usage(&UsageError { message, command: Some(invocation.command.name) });
    }
    let found = match (invocation.value("--cert"), invocation.value("--storage")) {
        (Some(cert), None) => Status::of_file(Path::new(cert)),
        (None, Some(folder)) => Status::of_folder(Path::new(folder)),
        (Some(_), Some(_)) => {
            let message = "`--cert` and `--storage` are two places for the same certificate".to_owned();
            return Output::usage(&UsageError { message, command: Some(invocation.command.name) });
        }
        (None, None) => match project(invocation) {
            Ok(project) => of_project(&project),
            Err(error) => return without_project(invocation, error),
        },
    };
    let status = match found {
        Ok(status) => status,
        Err(error) => return Output::error(&error, exit::FAILURE),
    };
    let now = now();
    let out = if invocation.has("--json") { status.json() + "\n" } else { text(&status, now) };
    let is_good = status.ends.is_some_and(|ends| ends > now);
    Output { out, err: String::new(), code: if is_good { exit::SUCCESS } else { exit::FAILURE } }
}

fn of_project(project: &Project) -> Result<Status, String> {
    let settings = settings::of(&project.manifest);
    let value = |key: &str| settings.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('='));
    let https = Https::of(value)?.ok_or("the server of this project has no TLS: its `rt.toml` has no table `[tls]`")?;
    let place = |path: PathBuf| project.folder.join(path);
    match https.source {
        Source::Files { cert, .. } => Status::of_file(&place(cert)),
        Source::Authority(authority) => Status::of_folder(&place(authority.storage)),
    }
}

fn text(status: &Status, now: i64) -> String {
    let ends = status.ends.map(|ends| {
        let days = (ends - now) / DAY;
        let left = if ends <= now { "it has ended".to_owned() } else { format!("in {days} days") };
        format!("{} ({left})", date::written(ends))
    });
    let attempt = status.attempt.as_ref().map(|attempt| {
        let result = attempt.error.as_ref().map_or("a new certificate".to_owned(), |error| format!("failed: {error}"));
        format!("{}, {result}", date::written(attempt.at))
    });
    let none = || "none".to_owned();
    let lines = [
        ("domains", status.domains.join(", ")),
        ("issuer", status.issuer.clone().unwrap_or_else(none)),
        ("ends", ends.unwrap_or_else(none)),
        ("last attempt", attempt.unwrap_or_else(none)),
    ];
    lines.map(|(name, value)| format!("{name:<12}  {value}\n")).concat()
}
