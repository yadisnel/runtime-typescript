//! `rt login` and `rt logout` (061 `contracts/api-registry.md`).

use std::io::{self, Write as _};
use std::thread::sleep;
use std::time::{Duration, Instant};

use rt_names::DEFAULT_REGISTRY;
use rt_pkg::account::{Account, Failure, Login, Start};
use rt_pkg::credentials::{Credentials, Kept, TOKEN_VARIABLE};
use rt_pkg::workflow::Workflow;
use rt_project::project::ProjectError;

use crate::args::{Invocation, UsageError};
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};

/// Why a command of a registry did nothing.
pub(super) enum Stopped {
    Usage(String),
    Project(ProjectError),
    Refused(String),
    Machine(String),
}

impl From<Failure> for Stopped {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Registry(trouble) => Self::Project(trouble),
            Failure::Refused(why) => Self::Refused(why),
        }
    }
}

impl From<ProjectError> for Stopped {
    fn from(error: ProjectError) -> Self {
        Self::Project(error)
    }
}

pub(super) fn shown(invocation: &Invocation, done: Result<Output, Stopped>) -> Output {
    match done {
        Ok(output) if invocation.has("--quiet") => Output { err: String::new(), ..output },
        Ok(output) => output,
        Err(Stopped::Usage(message)) => Output::usage(&UsageError { message, command: Some(invocation.command.name) }),
        Err(Stopped::Project(error)) => without_project(invocation, error),
        Err(Stopped::Refused(why)) => Output::error(&why, exit::FAILURE),
        Err(Stopped::Machine(why)) => Output::error(&why, exit::ENVIRONMENT),
    }
}

/// The address of `--registry`, or that of the project, or the one of rt outside of a project.
pub(super) fn registry(invocation: &Invocation) -> Result<String, Stopped> {
    let name = invocation.value("--registry");
    if name.is_none() && !invocation.has("--manifest-path") && project_is_missing(invocation) {
        return Ok(DEFAULT_REGISTRY.to_owned());
    }
    let place = project(invocation)?.place()?;
    let address = place.registries().registry(name).map(|address| address.trim_end_matches('/').to_owned());
    address.ok_or_else(|| Stopped::Usage(format!("`[registries]` has no `{}`", name.unwrap_or_default())))
}

fn project_is_missing(invocation: &Invocation) -> bool {
    rt_project::project::Project::path(invocation.folder(), None).is_err()
}

fn credentials() -> Result<Credentials, Stopped> {
    Credentials::of_user().ok_or_else(|| Stopped::Machine("`HOME` is not set".to_owned()))
}

/// The token of the environment.
fn given() -> Option<String> {
    std::env::var(TOKEN_VARIABLE).ok().filter(|token| !token.is_empty())
}

/// The account that publishes a package: that of the workflow of GitHub that runs, when nobody gives a token.
pub(super) fn publisher(registry: &str, package: &str) -> Result<Account, Stopped> {
    match Workflow::of(|name| std::env::var(name).ok()).filter(|_| given().is_none()) {
        Some(workflow) => Ok(workflow.account(registry, package)?),
        None => account(registry),
    }
}

/// The account of this machine in a registry.
pub(super) fn account(registry: &str) -> Result<Account, Stopped> {
    let token = match given() {
        Some(token) => Some(token),
        None => credentials()?.token(registry),
    };
    let message = || format!("there is no account for `{registry}`: run `rt login`, or set `{TOKEN_VARIABLE}`");
    Ok(Account::new(registry, Some(token.ok_or_else(|| Stopped::Refused(message()))?))?)
}

/// `rt login`.
pub fn login(invocation: &Invocation) -> Output {
    shown(invocation, logged_in(invocation))
}

fn logged_in(invocation: &Invocation) -> Result<Output, Stopped> {
    let registry = registry(invocation)?;
    let credentials = credentials()?;
    let mut account = Account::new(&registry, None)?;
    let start = account.start()?;
    let unwritten = |error: io::Error| Stopped::Machine(format!("cannot write the token: {error}"));
    // The person needs this before the command ends, also with `--quiet`.
    writeln!(io::stderr(), "open {} and write the code {}", start.page, start.code).map_err(unwritten)?;
    let token = wait(&mut account, &start)?;
    let place = match credentials.keep(&registry, &token).map_err(unwritten)? {
        Kept::Keyring => "the keyring of the system".to_owned(),
        Kept::File(path) => format!("`{}`", path.display()),
    };
    Ok(Output::note(format!("logged in to `{registry}`; the token is in {place}\n")))
}

/// Waits until the person ends in the browser.
fn wait(account: &mut Account, start: &Start) -> Result<String, Stopped> {
    let begin = Instant::now();
    let mut pause = start.interval;
    while begin.elapsed() < Duration::from_secs(start.lasts) {
        sleep(Duration::from_secs(pause));
        match account.poll(start)? {
            Login::Waiting => {}
            Login::Slower(more) => pause += more,
            Login::Done(token) => return Ok(token),
        }
    }
    Err(Stopped::Refused("the code ran out: run `rt login` again".to_owned()))
}

/// `rt logout`.
pub fn logout(invocation: &Invocation) -> Output {
    shown(invocation, logged_out(invocation))
}

fn logged_out(invocation: &Invocation) -> Result<Output, Stopped> {
    let registry = registry(invocation)?;
    let credentials = credentials()?;
    let Some(token) = credentials.token(&registry) else {
        return Ok(Output::note(format!("there is no account for `{registry}`\n")));
    };
    let ended = Account::new(&registry, Some(token)).and_then(|mut account| account.end());
    // Whatever the registry says, this machine forgets it.
    let failed = |error: io::Error| Stopped::Machine(format!("cannot forget the token: {error}"));
    credentials.forget(&registry).map_err(failed)?;
    let mut said = format!("logged out of `{registry}`\n");
    if ended.is_err() {
        said.push_str("warning: the registry did not cancel the token, which is valid until it expires\n");
    }
    Ok(Output::note(said))
}
