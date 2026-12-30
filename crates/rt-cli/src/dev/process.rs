//! The processes of the program that `rt dev` runs (041 FR-004, FR-005): the one that serves, the one that starts and
//! those that finish their requests.

use std::io::{self, ErrorKind};
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

use rt_std_http::address::PORT_VARIABLE;
use rt_std_http::dev::{BUILD_VARIABLE, HANDOVER_VARIABLE, HOST_VARIABLE, SOCKET_VARIABLE};

use crate::config_file;
use crate::dev::folder::Folder;

/// Where the debugger finds the program under `--inspect`.
pub const INSPECT_ADDRESS: &str = "127.0.0.1:9229";
/// The variable with the socket where a program says that it is ready (`sd_notify(3)`).
const NOTIFY_VARIABLE: &str = "NOTIFY_SOCKET";
const READY: &str = "READY=1";
/// How often a process that starts is asked whether it has ended.
const PERIOD: Duration = Duration::from_millis(20);
/// How long a process may take to finish: the 5 s of its requests and the end itself.
const GRACE: Duration = Duration::from_secs(6);

/// How the program runs, as the command line says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The folder of the project, where the program runs.
    pub project: Option<PathBuf>,
    /// `--port`.
    pub port: Option<u16>,
    /// `--host`.
    pub host: Option<String>,
    /// `--cores`.
    pub cores: Option<u16>,
    /// `--inspect`.
    pub is_inspected: bool,
    /// The arguments of the program.
    pub arguments: Vec<String>,
}

/// How a start ended.
#[derive(Debug)]
pub enum Start {
    /// The process of this build serves.
    Serves(u32),
    /// Another change came before the process was ready, and it was ended.
    Stale,
    /// The process ended before it was ready.
    Ended(ExitStatus),
}

/// The processes of the program.
#[derive(Debug)]
pub struct Processes {
    folder: Folder,
    options: Options,
    /// The builds that were started.
    builds: u32,
    /// The build whose pages the process that serves has.
    page: u32,
    current: Option<Child>,
    /// Those that finish their requests, with the time they have.
    leaving: Vec<(Child, Instant)>,
}

/// Ends a process that has nothing to finish.
fn end(mut child: Child) {
    // It fails only for a process that has ended, and waiting for it tells the system to forget it.
    let _ = child.kill();
    let _ = child.wait();
}

impl Processes {
    /// No process yet; their sockets go in `folder`.
    #[must_use]
    pub fn new(folder: Folder, options: Options) -> Self {
        Self { folder, options, builds: 0, page: 0, current: None, leaving: Vec::new() }
    }

    /// Starts `executable` and waits until it serves in the place of the process before, which goes on if this one does
    /// not get to. `is_stale` is asked now and then whether to stop waiting. A process that `keeps_pages` has the pages
    /// of the one before, and the number of their build.
    ///
    /// # Errors
    ///
    /// The system error of starting it, or of the socket where it says that it is ready.
    pub fn start(
        &mut self,
        (executable, keeps_pages): (&Path, bool),
        mut is_stale: impl FnMut() -> bool,
    ) -> io::Result<Start> {
        if self.options.is_inspected {
            // A process that the debugger has stopped hands nothing over.
            self.current.take().into_iter().for_each(end);
        }
        self.builds += 1;
        let page = if keeps_pages { self.page } else { self.builds };
        let path = self.folder.ready(self.builds);
        let ready = UnixDatagram::bind(&path)?;
        ready.set_read_timeout(Some(PERIOD))?;
        let mut child = self.command(executable, page, &path).spawn()?;
        let result = loop {
            // What it said before it ended is read after the end is known.
            let ended = child.try_wait();
            match (is_ready(&ready), ended) {
                (Ok(Some(true)), _) => break Ok(Start::Serves(page)),
                (Err(error), _) | (_, Err(error)) => break Err(error),
                (Ok(None), Ok(Some(status))) => break Ok(Start::Ended(status)),
                _ => {}
            }
            if is_stale() {
                break Ok(Start::Stale);
            }
        };
        let _ = std::fs::remove_file(&path);
        if let Ok(Start::Serves(_)) = result {
            self.page = page;
            let limit = Instant::now() + GRACE;
            self.leaving.extend(self.current.replace(child).map(|old| (old, limit)));
        } else {
            end(child);
        }
        result
    }

    fn command(&self, executable: &Path, page: u32, ready: &Path) -> Command {
        let options = &self.options;
        let mut command = if options.is_inspected {
            let mut debugger = Command::new("gdbserver");
            debugger.arg("--once").arg(INSPECT_ADDRESS).arg(executable);
            debugger
        } else {
            Command::new(executable)
        };
        command.args(&options.arguments);
        if let Some(project) = &options.project {
            command.current_dir(project);
            config_file::tell(&mut command, project, config_file::given().as_deref());
        }
        command.env(SOCKET_VARIABLE, self.folder.hub()).env(BUILD_VARIABLE, page.to_string());
        command.env(NOTIFY_VARIABLE, ready);
        if options.is_inspected {
            command.env_remove(HANDOVER_VARIABLE);
        } else {
            command.env(HANDOVER_VARIABLE, self.folder.handover());
        }
        command.envs(options.port.map(|port| (PORT_VARIABLE, port.to_string())));
        command.envs(options.cores.map(|cores| (rt_names::env_var("CORES"), cores.to_string())));
        match &options.host {
            Some(host) => command.env(HOST_VARIABLE, host),
            None => command.env_remove(HOST_VARIABLE),
        };
        command
    }

    /// How the process that served ended, when it did on its own since the last call.
    pub fn ended(&mut self) -> Option<ExitStatus> {
        let now = Instant::now();
        let (late, leaving) = self.leaving.drain(..).partition::<Vec<_>, _>(|(_, limit)| *limit <= now);
        for (child, _) in late {
            end(child);
        }
        // One that cannot be asked is asked again until its time ends.
        self.leaving = leaving.into_iter().filter_map(still_runs).collect();
        let status = self.current.as_mut()?.try_wait().ok().flatten()?;
        self.current = None;
        Some(status)
    }

    /// Whether a process serves.
    #[must_use]
    pub fn is_serving(&self) -> bool {
        self.current.is_some()
    }

    /// How many processes finish their requests.
    #[must_use]
    pub fn leaving(&self) -> usize {
        self.leaving.len()
    }
}

fn still_runs((mut child, limit): (Child, Instant)) -> Option<(Child, Instant)> {
    if matches!(child.try_wait(), Ok(Some(_))) { None } else { Some((child, limit)) }
}

/// Waits a moment for a message of the process: whether it says that it is ready, or `None` without a message.
fn is_ready(socket: &UnixDatagram) -> io::Result<Option<bool>> {
    let mut buffer = [0; 256];
    match socket.recv(&mut buffer) {
        Ok(length) => Ok(Some(String::from_utf8_lossy(&buffer[..length]).lines().any(|line| line == READY))),
        Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

impl Drop for Processes {
    fn drop(&mut self) {
        let leaving = self.leaving.drain(..).map(|(child, _)| child);
        leaving.chain(self.current.take()).for_each(end);
    }
}
