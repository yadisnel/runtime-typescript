//! `rt doctor`: what this machine needs to build and run programs of rt, each thing with what fixes it (040 FR-010).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rt_names::{LINUX_ARM64, LINUX_X64, TARGETS, Target};
use rt_project::project::{ProjectError, toolchain};

use crate::args::Invocation;
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};
use crate::crates::uses_rust;
use crate::toolchain::missing;

/// How a thing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// As it should.
    Good,
    /// rt works without it, slower or with a part less.
    Lacking,
    /// rt does not work without it.
    Bad,
}

/// A thing that was looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// How it is.
    pub state: State,
    /// What was found.
    pub found: String,
    /// What fixes it; empty when nothing is needed.
    pub fix: String,
}

impl Check {
    fn good(found: impl Into<String>) -> Self {
        Self { state: State::Good, found: found.into(), fix: String::new() }
    }

    fn lacking(found: impl Into<String>, fix: impl Into<String>) -> Self {
        Self { state: State::Lacking, found: found.into(), fix: fix.into() }
    }

    fn bad(found: impl Into<String>, fix: impl Into<String>) -> Self {
        Self { state: State::Bad, found: found.into(), fix: fix.into() }
    }
}

/// The reactor that the runtime chooses in a machine: whether it is `io_uring`, and why.
pub type Reactor = Option<(bool, String)>;

/// The machine the checks look at.
#[derive(Clone, Debug)]
pub struct Machine {
    /// The folder where its files start: `/`.
    pub root: PathBuf,
    /// The folder of the toolchain.
    pub toolchain: PathBuf,
    /// Its operating system and architecture, as Rust names them.
    pub platform: (&'static str, &'static str),
    /// What the runtime would use; none outside Linux.
    pub reactor: Reactor,
    /// What a program prints with some arguments; none when it is not installed or fails.
    pub ask: fn(&str, &[&str]) -> Option<String>,
}

impl Machine {
    fn here() -> Self {
        Self {
            root: PathBuf::from("/"),
            toolchain: toolchain(),
            platform: (std::env::consts::OS, std::env::consts::ARCH),
            reactor: reactor(),
            ask,
        }
    }

    /// The target whose programs this machine runs.
    fn target(&self) -> Option<Target> {
        match self.platform {
            ("linux", "x86_64") => Some(LINUX_X64),
            ("linux", "aarch64") => Some(LINUX_ARM64),
            _ => None,
        }
    }
}

#[cfg(target_os = "linux")]
fn reactor() -> Reactor {
    let choice = rt_runtime::backend::choose(None, None, rt_runtime::probe()).ok()?;
    Some((choice.backend == rt_runtime::Backend::IoUring, choice.reason))
}

#[cfg(not(target_os = "linux"))]
const fn reactor() -> Reactor {
    None
}

fn ask(program: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(program).args(arguments).stdin(Stdio::null()).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Prints how each thing is.
pub fn run(invocation: &Invocation) -> Output {
    let crates = match project(invocation) {
        Ok(project) => uses_rust(&project),
        Err(ProjectError::Missing(_)) if invocation.value("--manifest-path").is_none() => false,
        Err(error) => return without_project(invocation, error),
    };
    let checks = checks(&Machine::here(), crates);
    let quiet = invocation.has("--quiet");
    let shown = checks.iter().filter(|check| !quiet || check.state == State::Bad).map(line);
    let code = if checks.iter().any(|check| check.state == State::Bad) { exit::ENVIRONMENT } else { exit::SUCCESS };
    Output { out: shown.collect::<Vec<_>>().concat(), code, ..Output::default() }
}

fn line(check: &Check) -> String {
    let state = match check.state {
        State::Good => "ok     ",
        State::Lacking => "warning",
        State::Bad => "error  ",
    };
    let fix = if check.fix.is_empty() { String::new() } else { format!("         fix: {}\n", check.fix) };
    format!("{state}  {}\n{fix}", check.found)
}

/// Looks at everything; at Rust and Docker only for a project with crates.
#[must_use]
pub fn checks(machine: &Machine, crates: bool) -> Vec<Check> {
    let mut out = vec![platform(machine)];
    out.extend(machine.reactor.as_ref().map(kernel));
    out.push(library(machine));
    out.extend(TARGETS.iter().map(|target| runtime(machine, *target)));
    out.extend(machine.target().map(|target| glibc(machine, target)));
    if crates {
        out.extend([rust(machine), docker(machine)]);
    }
    out
}

fn platform(machine: &Machine) -> Check {
    let (system, architecture) = machine.platform;
    match machine.target() {
        Some(target) => Check::good(format!("this machine is {}", target.name)),
        None => Check::bad(
            format!("this machine is {system} on {architecture}, and rt runs on Linux on x86_64 and arm64"),
            "run rt in a Linux machine or container",
        ),
    }
}

fn kernel((io_uring, reason): &(bool, String)) -> Check {
    if *io_uring {
        return Check::good(reason);
    }
    let fix = "use Linux 5.15 or later; in Docker, allow io_uring in the seccomp profile";
    Check::lacking(format!("programs use epoll, which is slower: {reason}"), fix)
}

/// The command that installs the toolchain again.
const REINSTALL: &str = "install rt again with `rt upgrade`";

fn library(machine: &Machine) -> Check {
    let folder = machine.toolchain.join("std");
    if folder.is_dir() {
        return Check::good(format!("the toolchain is in `{}`", machine.toolchain.display()));
    }
    Check::bad(format!("the toolchain has no standard library in `{}`", folder.display()), REINSTALL)
}

fn runtime(machine: &Machine, target: Target) -> Check {
    match missing(&machine.toolchain, target) {
        None => Check::good(format!("the toolchain builds for {}", target.name)),
        Some(path) => {
            Check::bad(format!("rt cannot build for {}: there is no `{}`", target.name, path.display()), REINSTALL)
        }
    }
}

/// The files with which a program is linked against the glibc of the machine.
fn glibc(machine: &Machine, target: Target) -> Check {
    let architecture = target.gnu_triple.split('-').next().unwrap_or_default();
    let folders = [format!("usr/lib/{architecture}-linux-gnu"), "usr/lib64".to_owned(), "usr/lib".to_owned()];
    let has_all = |folder: &Path| ["crt1.o", "libc.so"].iter().all(|file| folder.join(file).exists());
    match folders.iter().map(|folder| machine.root.join(folder)).find(|folder| has_all(folder)) {
        Some(folder) => Check::good(format!("`--libc gnu` links with the glibc of `{}`", folder.display())),
        None => Check::lacking(
            "there are no glibc files for `rt build --libc gnu`; other builds do not need them",
            "`apt install libc6-dev`, or `dnf install glibc-devel`",
        ),
    }
}

fn rust(machine: &Machine) -> Check {
    let Some(version) = (machine.ask)("rustc", &["--version"]) else {
        return Check::bad(
            "the project has Rust crates, and `rustc` is not installed",
            "install Rust from https://rustup.rs",
        );
    };
    let installed = (machine.ask)("rustup", &["target", "list", "--installed"]);
    let lacking: Vec<&str> = TARGETS
        .iter()
        .map(|target| target.musl_triple)
        .filter(|triple| installed.as_ref().is_some_and(|all| !all.lines().any(|line| line == *triple)))
        .collect();
    if lacking.is_empty() {
        return Check::good(version);
    }
    let lacking = lacking.join(" ");
    Check::lacking(format!("{version} cannot build crates for {lacking}"), format!("`rustup target add {lacking}`"))
}

fn docker(machine: &Machine) -> Check {
    match (machine.ask)("docker", &["version", "--format", "{{.Server.Version}}"]) {
        Some(version) => Check::good(format!("Docker {version}")),
        None => Check::lacking(
            "Docker does not answer; crates with C code are built in it for the other architecture",
            "install Docker and start it",
        ),
    }
}
