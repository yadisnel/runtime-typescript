//! Programs of a suite run with a limit of memory: one that asks for memory without end is a test that fails, and does
//! not leave the machine without any.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

/// The most memory that a program takes with the ones it starts, in KiB: 2 GiB.
const LIMIT: u64 = 2 * 1024 * 1024;
/// The time between two looks at the memory of a program.
const INTERVAL: Duration = Duration::from_millis(100);

/// Why a program has no output.
#[derive(Debug)]
pub enum Stop {
    /// It does not start, or its memory cannot be read.
    Io(io::Error),
    /// It took more memory than the limit, in KiB, and was killed.
    Memory(u64),
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::Memory(limit) => write!(f, "killed: it took more than {} MiB of memory", limit / 1024),
        }
    }
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// The command that runs `program`, an executable of rt, on one core. The modules of a program run on every core, and each
/// one would write its output.
#[must_use]
pub fn on_one_core(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.env("RT_CORES", "1");
    command
}

/// What `command` writes and how it ends.
///
/// # Errors
///
/// A program that does not start, and one that takes more than 2 GiB with the ones it starts, which are killed with it.
pub fn output(command: &mut Command) -> Result<Output, Stop> {
    output_within(command, LIMIT)
}

/// Whether `command` ends well. One that takes too much memory does not.
///
/// # Errors
///
/// A program that does not start.
pub fn passes(command: &mut Command) -> Result<bool, String> {
    match output(command) {
        Ok(output) => Ok(output.status.success()),
        Err(Stop::Memory(_)) => Ok(false),
        Err(Stop::Io(error)) => Err(format!("{}: {error}", command.get_program().display())),
    }
}

fn output_within(command: &mut Command, limit: u64) -> Result<Output, Stop> {
    let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let id = child.id();
    let (done, ended) = channel::<()>();
    std::thread::scope(|scope| {
        let watcher = scope.spawn(move || watch(id, limit, &ended));
        let output = child.wait_with_output();
        drop(done);
        match watcher.join() {
            Ok(Some(stop)) => Err(stop),
            Ok(None) => Ok(output?),
            Err(_) => Err(Stop::Io(io::Error::other("the watcher of the memory failed"))),
        }
    })
}

/// Looks at the memory of the program `id` until `ended` closes. Kills it when it takes more than `limit`, or when its
/// memory cannot be read, and says so.
fn watch(id: u32, limit: u64, ended: &Receiver<()>) -> Option<Stop> {
    while ended.recv_timeout(INTERVAL) == Err(RecvTimeoutError::Timeout) {
        let (tree, stop) = match processes() {
            Ok(all) => {
                let (tree, memory) = tree(&all, id);
                (tree, (memory > limit).then_some(Stop::Memory(limit)))
            }
            Err(error) => (vec![id], Some(Stop::Io(error))),
        };
        if let Some(stop) = stop {
            return Some(kill(&tree).err().map_or(stop, Stop::Io));
        }
    }
    None
}

/// A process: the one that started it and its memory in KiB.
type Process = (u32, u64);

/// The program `id` with all that it started, and the memory of them together.
fn tree(all: &BTreeMap<u32, Process>, id: u32) -> (Vec<u32>, u64) {
    let mut tree = vec![id];
    let mut at = 0;
    while let Some(parent) = tree.get(at).copied() {
        tree.extend(all.iter().filter(|(id, (of, _))| *of == parent && **id != parent).map(|(id, _)| *id));
        at += 1;
    }
    let memory = tree.iter().filter_map(|id| all.get(id)).map(|(_, memory)| memory).sum();
    (tree, memory)
}

/// The processes of the machine.
fn processes() -> io::Result<BTreeMap<u32, Process>> {
    let proc = Path::new("/proc");
    if proc.join("self/status").exists() {
        let ids = std::fs::read_dir(proc)?.flatten().filter_map(|entry| entry.file_name().to_str()?.parse().ok());
        // A process that ended meanwhile has no file.
        return Ok(ids
            .filter_map(|id| Some((id, status(&std::fs::read_to_string(proc.join(format!("{id}/status"))).ok()?)?)))
            .collect());
    }
    let listed = Command::new("ps").args(["-axo", "pid=,ppid=,rss="]).output()?;
    if !listed.status.success() {
        return Err(io::Error::other("`ps` does not list the processes"));
    }
    Ok(String::from_utf8_lossy(&listed.stdout).lines().filter_map(line).collect())
}

/// The process in the text of a file `/proc/<id>/status`. One that has ended has no memory.
fn status(text: &str) -> Option<Process> {
    let value =
        |key: &str| text.lines().find_map(|line| line.strip_prefix(key)?.split_whitespace().next()?.parse().ok());
    Some((u32::try_from(value("PPid:")?).ok()?, value("VmRSS:").unwrap_or(0)))
}

/// The process in a line of `ps`: its number, the one of its parent and its memory.
fn line(line: &str) -> Option<(u32, Process)> {
    let mut words = line.split_whitespace();
    Some((words.next()?.parse().ok()?, (words.next()?.parse().ok()?, words.next()?.parse().ok()?)))
}

/// Kills `processes`. Some may have ended before.
fn kill(processes: &[u32]) -> io::Result<()> {
    let ids = processes.iter().map(u32::to_string);
    Command::new("sh").args(["-c", "kill -9 \"$@\"", "sh"]).args(ids).output().map(|_| ())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn a_program_under_the_limit_gives_its_output() {
        let output = output(&mut shell("sleep 0.3; echo out; echo err >&2; exit 3")).expect("it runs");
        assert_eq!((output.stdout.as_slice(), output.stderr.as_slice()), (&b"out\n"[..], &b"err\n"[..]));
        assert_eq!(output.status.code(), Some(3));
    }

    #[test]
    fn a_program_over_the_limit_is_killed_with_the_ones_it_started() {
        let started = Instant::now();
        // The `sleep` keeps the output open, so the wait ends only if it is killed too.
        let stop = output_within(&mut shell("sleep 60 & wait"), 1).expect_err("it is over the limit");
        assert!(matches!(stop, Stop::Memory(1)), "{stop}");
        assert!(started.elapsed() < Duration::from_secs(30));
    }

    #[test]
    fn the_memory_is_that_of_the_program_and_all_that_it_started() {
        let all = BTreeMap::from([(1, (0, 100)), (2, (1, 10)), (3, (2, 20)), (4, (3, 30)), (5, (1, 1000))]);
        assert_eq!(tree(&all, 2), (vec![2, 3, 4], 60));
        assert_eq!(tree(&all, 9), (vec![9], 0));
    }

    #[test]
    fn both_systems_say_the_parent_and_the_memory() {
        assert_eq!(status("Name:\tsh\nPPid:\t7\nVmRSS:\t  2048 kB\n"), Some((7, 2048)));
        assert_eq!(status("Name:\tsh\nPPid:\t7\n"), Some((7, 0)));
        assert_eq!(line("  12     7   2048"), Some((12, (7, 2048))));
        assert_eq!(line("no process"), None);
    }

    #[test]
    fn a_program_that_does_not_start_is_an_error() {
        let error = passes(&mut Command::new("/absent/program")).expect_err("there is none");
        assert!(error.starts_with("/absent/program: "), "{error}");
        assert_eq!(passes(&mut shell("exit 1")), Ok(false));
        assert_eq!(passes(&mut shell("exit 0")), Ok(true));
    }

    #[test]
    fn the_reason_names_the_limit() {
        assert_eq!(Stop::Memory(LIMIT).to_string(), "killed: it took more than 2048 MiB of memory");
    }
}
