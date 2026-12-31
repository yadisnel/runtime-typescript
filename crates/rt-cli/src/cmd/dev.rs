//! `rt dev`: the program runs, and each change of the project builds it again and starts it in the place of the one
//! that serves.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use rt_json_core::{Object, Value};
use rt_project::analysis::analyse_with;
use rt_project::assets::{Making, Style};
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError, toolchain};
use rt_project::trace::Traced;
use rt_std_http::address::{self, PORT_VARIABLE};
use rtc_cache::Store;
use rtc_diag::{Report, Severity, Source, json, terminal};

use crate::args::{Invocation, UsageError};
use crate::assets::{KeptImages, Placing};
use crate::build::{Failure, Settings, build_with, lower};
use crate::cmd::build::{settings, with_crates};
use crate::cmd::check::{printed, without_project};
use crate::cmd::clean::PROJECT_CACHE;
use crate::cmd::project;
use crate::cmd::session::ready;
use crate::commands::{Output, exit};
use crate::comptime;
use crate::dev::changes::Changes;
use crate::dev::folder::Folder;
use crate::dev::hub::Hub;
use crate::dev::process::{INSPECT_ADDRESS, Options, Processes, Start};
use crate::record::Records;
use crate::stills;
use crate::watch::folders;
use crate::worker;

/// The folder of the executable, in the cache of the project: `dist` is of `rt build`.
const EXECUTABLES: &str = "dev";
/// How often the processes are looked at while no file changes.
const PERIOD: Duration = Duration::from_millis(100);
/// The files that the program reads when it starts, which no build has inside.
const READ_AT_START: [&str; 2] = ["rt.config", "migrations/"];
/// What opens a page in the browser.
const OPENER: &str = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };

/// Runs the project until somebody ends it.
pub fn run(invocation: &Invocation) -> Output {
    match Session::new(invocation) {
        Ok(session) => session.run(),
        Err(output) => output,
    }
}

/// A build that ended well.
#[derive(Debug)]
struct Made {
    executable: PathBuf,
    /// Its style sheets; none when it is the build before.
    styles: Option<Styles>,
    /// What the compiler warns of.
    output: Output,
}

/// The style sheets of a build, by the package and the path of each one.
type Styles = BTreeMap<String, Style>;

/// A build that failed: what the terminal shows, and the same for the browser.
#[derive(Debug)]
struct Wrong {
    output: Output,
    diagnostics: Vec<Value>,
}

impl Wrong {
    /// A failure without a place in the code.
    fn plain(output: Output) -> Self {
        let message = output.err.trim_end().trim_start_matches("error: ");
        let members = [("severity", Severity::Error.name()), ("message", message), ("frame", output.err.trim_end())];
        let object = Object::from_iter(members.map(|(name, text)| (name, Value::from(text))));
        Self { diagnostics: vec![object.into()], output }
    }

    fn found(invocation: &Invocation, report: &Report, sources: &[Source]) -> Self {
        let output = Output { code: exit::FAILURE, ..printed(invocation, report, sources) };
        Self { diagnostics: framed(report, sources), output }
    }
}

/// The diagnostics as the browser shows them: the objects of `--format json` with the text of the terminal.
fn framed(report: &Report, sources: &[Source]) -> Vec<Value> {
    let with_frame = |diagnostic| {
        let one = Report { diagnostics: vec![diagnostic], hidden: Vec::new(), errors: 0, warnings: 0 };
        let object = json::objects(&one, sources).into_iter().next().and_then(|value| value.as_object().cloned());
        let mut object = object.unwrap_or_default();
        object.insert("frame", terminal::render(&one, sources, false).trim_end());
        Value::from(object)
    };
    report.diagnostics.iter().cloned().map(with_frame).collect()
}

/// Builds the project as it is now. The first build of a session is made again when nothing changed, to know its style
/// sheets.
fn made(invocation: &Invocation, is_first: bool) -> Result<Made, Wrong> {
    let project = project(invocation).and_then(|project| ready(invocation, project));
    let project = project.map_err(|error| unread(invocation, error))?;
    let cache = project.root().join(PROJECT_CACHE);
    let placing = if is_first { Placing::Beside } else { Placing::BesideOthers };
    let settings = Settings { out: cache.join(EXECUTABLES), cdn: None, placing, ..settings(invocation, &project) };
    let settings = with_crates(invocation, &project, settings).map_err(|error| unread(invocation, error))?;
    let records = Records::new(&project, &settings).map_err(|error| unread(invocation, error))?;
    if let Some((executable, _)) = records.unchanged().filter(|_| !is_first) {
        return Ok(Made { executable, styles: None, output: Output::default() });
    }
    deep(|| compiled(invocation, &project, &settings, &records))
}

fn unread(invocation: &Invocation, error: ProjectError) -> Wrong {
    match error {
        ProjectError::Wrong(report, sources) => Wrong::found(invocation, &report, &sources),
        missing @ ProjectError::Missing(_) => Wrong::plain(without_project(invocation, missing)),
    }
}

fn compiled(invocation: &Invocation, project: &Project, settings: &Settings, records: &Records) -> Result<Made, Wrong> {
    let files = Traced::new(&Disk, &records.written);
    let store = Store::new(settings.cache.clone());
    let kept = KeptImages(&store);
    let making = Making::Whole { kept: &kept };
    let analysis = analyse_with(project, &[], (Threads::of(invocation.value("--jobs")), making), &files);
    let mut analysis = analysis.map_err(|error| unread(invocation, error))?;
    let report = Report::new(std::mem::take(&mut analysis.found));
    if report.fails(project.manifest.on("build.deny_warnings")) {
        return Err(Wrong::found(invocation, &report, &analysis.sources));
    }
    analysis.checked = analysis.checked.link();
    let done = lower(&analysis, settings).and_then(|mut lowered| {
        comptime::resolve(&mut lowered, (project, &analysis), settings, &files)?;
        let pages = stills::section(analysis.worker.as_ref().map(worker::gone).unwrap_or_default())?;
        build_with(project, lowered, (&analysis.assets, &pages), settings)
    });
    let done = done.map_err(|failure| match failure {
        Failure::Other(message) => Wrong::plain(Output::error(&message, exit::FAILURE)),
        Failure::Found(found) => Wrong::found(invocation, &Report::new(found), &analysis.sources),
    })?;
    if report.diagnostics.is_empty() && done.warnings.is_empty() {
        records.keep(&files.finish(), &done.files);
    }
    let mut output = printed(invocation, &report, &analysis.sources);
    for warning in &done.warnings {
        // Writing to a string cannot fail.
        let _ = writeln!(output.err, "warning: {warning}");
    }
    Ok(Made { executable: done.executable, styles: Some(analysis.assets.styles), output })
}

/// Whether `path` is of a style sheet, whose text is not in the program.
fn is_sheet(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("css"))
}

/// Where each style sheet that changed from `before` to `after` was and is, when nothing else did: `changed` has the
/// files that are not as they were in `before`. The names of the classes are in the program and in its pages.
fn restyled(before: &Styles, after: &Styles, changed: &[PathBuf]) -> Option<Vec<(String, String)>> {
    if !changed.iter().all(|path| is_sheet(path)) || !before.keys().eq(after.keys()) {
        return None;
    }
    let pairs = || before.values().zip(after.values());
    if pairs().any(|(old, new)| old.module != new.module) {
        return None;
    }
    let others = pairs().filter(|(old, new)| old.address != new.address);
    let moved: Vec<_> = others.map(|(old, new)| (old.address.clone(), new.address.clone())).collect();
    (!moved.is_empty()).then_some(moved)
}

/// What tells two executables apart: a build that changes one writes another file in its place.
type Stamp = Option<(std::time::SystemTime, u64)>;

fn stamp(executable: &Path) -> Stamp {
    let about = executable.metadata().ok()?;
    Some((about.modified().ok()?, about.len()))
}

struct Session<'a> {
    invocation: &'a Invocation,
    hub: Hub,
    processes: Processes,
    changes: Changes,
    /// The executable of the process that serves.
    serves: Stamp,
    /// The style sheets of the pages that it has.
    styles: Styles,
    /// What changed since that executable was built.
    pending: Vec<PathBuf>,
    /// The build of its pages, when only its style sheets were known to be others.
    restyled: Option<u32>,
    /// Whether no build was tried yet.
    is_first: bool,
    /// Whether the page is still to be opened.
    opens: bool,
}

impl<'a> Session<'a> {
    fn new(invocation: &'a Invocation) -> Result<Self, Output> {
        let folders = folders(invocation).map_err(|error| without_project(invocation, error))?;
        let folder = Folder::new(&std::env::temp_dir());
        let hub = folder.and_then(|folder| Ok((Hub::new(&folder.hub(), !invocation.has("--no-reload"))?, folder)));
        let failed = |error| Output::error(&format!("cannot make the sockets of `rt dev`: {error}"), exit::ENVIRONMENT);
        let (hub, folder) = hub.map_err(failed)?;
        let options = Options { project: folders.first().cloned(), ..options(invocation)? };
        let processes = Processes::new(folder, options);
        let (changes, opens) = (Changes::new(folders), invocation.has("--open"));
        let (styles, pending) = (Styles::new(), Vec::new());
        Ok(Self {
            invocation,
            hub,
            processes,
            changes,
            serves: None,
            styles,
            pending,
            restyled: None,
            is_first: true,
            opens,
        })
    }

    fn run(mut self) -> Output {
        let mut changed = Vec::new();
        loop {
            changed = self.turn(&changed);
            while changed.is_empty() {
                changed = self.changes.wait(PERIOD);
                if let Some(status) = self.processes.ended() {
                    self.serves = None;
                    self.say(&format!("the program ended with {}\n", told(status)));
                }
            }
            match folders(self.invocation) {
                Ok(folders) => self.changes = self.changes.within(folders),
                // Without a manifest there is nothing to wait for.
                Err(error) => return without_project(self.invocation, error),
            }
        }
    }

    /// Prints what is not an error.
    fn say(&self, text: &str) {
        if !self.invocation.has("--quiet") {
            // Without a reader the program goes on.
            let _ = Output::note(text.to_owned()).print();
        }
    }

    /// Builds the project after `changed` and puts it to serve; the changes that came meanwhile.
    fn turn(&mut self, changed: &[PathBuf]) -> Vec<PathBuf> {
        let start = Instant::now();
        self.hub.building();
        self.pending.extend_from_slice(changed);
        let is_first = std::mem::replace(&mut self.is_first, false);
        let made = match made(self.invocation, is_first) {
            Ok(made) => made,
            Err(wrong) => {
                let _ = wrong.output.print();
                self.hub.failed(wrong.diagnostics);
                self.say("waiting for changes\n");
                return Vec::new();
            }
        };
        let _ = made.output.print();
        let executable = stamp(&made.executable);
        if executable == self.serves && self.processes.is_serving() && !changed.iter().any(|path| is_read(path)) {
            // A change of the program that came while a style sheet was built went in the same executable.
            let late = self.restyled.take_if(|_| !self.pending.iter().all(|path| is_sheet(path)));
            late.map_or_else(|| self.hub.unchanged(), |build| self.hub.serves(build));
            self.pending.clear();
            return Vec::new();
        }
        let built = start.elapsed();
        self.start(made, executable, built)
    }

    fn start(&mut self, made: Made, stamp: Stamp, built: Duration) -> Vec<PathBuf> {
        let Made { executable, styles, .. } = made;
        let executable = executable.as_path();
        let styles = styles.unwrap_or_default();
        let moved = restyled(&self.styles, &styles, &self.pending).filter(|_| self.processes.is_serving());
        if self.invocation.has("--inspect") {
            self.say(&debugger(executable));
        }
        let mut newer = Vec::new();
        let changes = &mut self.changes;
        let started = self.processes.start((executable, moved.is_some()), || {
            newer = changes.wait(Duration::ZERO);
            !newer.is_empty()
        });
        let message = match started {
            Ok(Start::Serves(number)) => {
                (self.serves, self.styles) = (stamp, styles);
                self.pending.clear();
                self.restyled = moved.as_ref().map(|_| number);
                match moved {
                    Some(moved) => self.hub.restyles(&moved),
                    None => self.hub.serves(number),
                }
                let url = url(place(self.invocation));
                self.say(&format!("built in {} ms, serving {url}\n", built.as_millis()));
                if std::mem::take(&mut self.opens) {
                    self.open(&url);
                }
                return newer;
            }
            Ok(Start::Stale) => return newer,
            // A program that serves nothing does its work and ends.
            Ok(Start::Ended(status)) if status.success() => {
                self.hub.unchanged();
                self.say("the program ended\n");
                return newer;
            }
            Ok(Start::Ended(status)) => format!("the program ended with {} before it was ready", told(status)),
            Err(error) => {
                let program = if self.invocation.has("--inspect") { "gdbserver" } else { "the program" };
                format!("cannot run {program}: {error}")
            }
        };
        let wrong = Wrong::plain(Output::error(&message, exit::FAILURE));
        let _ = wrong.output.print();
        self.hub.failed(wrong.diagnostics);
        newer
    }

    fn open(&self, url: &str) {
        let opened = Command::new(OPENER).arg(url).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if !opened.is_ok_and(|status| status.success()) {
            self.say(&format!("warning: `{OPENER}` cannot open {url}\n"));
        }
    }
}

/// Whether the program reads `path` when it starts.
fn is_read(path: &Path) -> bool {
    let path = path.to_string_lossy();
    READ_AT_START.iter().any(|name| path.contains(&format!("/{name}")))
}

fn options(invocation: &Invocation) -> Result<Options, Output> {
    // The numbers were checked when the arguments were read.
    let number = |name| invocation.value(name).and_then(|n| n.parse().ok());
    let host = invocation.value("--host").map(str::to_owned);
    if let Some(host) = host.as_ref().filter(|host| host.parse::<IpAddr>().is_err()) {
        let message = format!("`--host` is an address, such as `0.0.0.0`, not `{host}`");
        return Err(Output::usage(&UsageError { message, command: Some(invocation.command.name) }));
    }
    Ok(Options {
        project: None,
        port: number("--port"),
        host,
        cores: number("--cores"),
        is_inspected: invocation.has("--inspect"),
        arguments: invocation.rest.clone(),
    })
}

/// How a process ended, for a person.
fn told(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt as _;
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("the code {code}"),
        (None, Some(signal)) => format!("the signal {signal}"),
        (None, None) => "no code".to_owned(),
    }
}

/// Where the program listens.
fn place(invocation: &Invocation) -> (IpAddr, u16) {
    let manifest = project(invocation).ok().map(|project| project.manifest);
    let host = manifest.as_ref().and_then(|manifest| manifest.text("server.hostname").parse().ok());
    let port = manifest.as_ref().and_then(|manifest| manifest.number("server.port")?.try_into().ok());
    let given = |name| invocation.value(name);
    let variable = std::env::var(PORT_VARIABLE).ok().and_then(|port| port.parse().ok());
    (
        given("--host").and_then(|host| host.parse().ok()).or(host).unwrap_or(address::DEFAULT.ip()),
        given("--port").and_then(|port| port.parse().ok()).or(variable).or(port).unwrap_or(address::DEFAULT.port()),
    )
}

/// Where the browser finds a program that listens on `host`: at this machine when that is all its addresses.
fn url((host, port): (IpAddr, u16)) -> String {
    match host {
        host if host.is_unspecified() || host.is_loopback() => format!("http://localhost:{port}/"),
        IpAddr::V6(host) => format!("http://[{host}]:{port}/"),
        IpAddr::V4(host) => format!("http://{host}:{port}/"),
    }
}

/// The command that connects to the program with the printers of its values.
fn debugger(executable: &Path) -> String {
    let script = toolchain().join("debug/rt_gdb.py");
    format!(
        "the program waits for gdb:\n  gdb -q -iex 'source {}' -ex 'target remote {INSPECT_ADDRESS}' '{}'\n",
        script.display(),
        executable.display()
    )
}

#[cfg(test)]
#[path = "dev_tests.rs"]
mod tests;
