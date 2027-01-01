//! The process that evaluates the calls of `comptime`: this program again, which confines itself
//! before it runs any code of the project.

use std::io::{self, Read, Write as _};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use rt_project::pool::try_deep;
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::confine::{self, Allowed, confine};
use rtc_comptime::wire::{Request, answer_of};
use rtc_comptime::worker::{Answer, Failure, Reason, give, run, stop};
use rtc_comptime::world::{Denied, declared_paths};

/// The argument that makes `rt` a worker. It is no name of a command, so no person writes it by chance.
pub const WORKER: &str = "@comptime";
/// How long a worker has to say that its time ended before the build stops it.
const GRACE: Duration = Duration::from_secs(5);
/// The part of the memory of a worker that is not for the objects of the closures: the compiler and the code.
const OVERHEAD: u64 = 512 << 20;
/// How many of its last lines are told of a worker that ended without an answer.
const LINES_TOLD: usize = 3;
/// The bytes that are shown of what the functions print, which a build has in its own memory.
const PRINTED: u64 = 16 << 20;

/// What a worker can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The bytes of its address space.
    pub memory: u64,
    /// How long it runs.
    pub time: Duration,
}

impl Limits {
    /// The bytes of its objects.
    #[must_use]
    pub const fn heap(self) -> u64 {
        if self.memory > 2 * OVERHEAD { self.memory - OVERHEAD } else { self.memory / 2 }
    }
}

/// What a process wrote.
struct Written {
    out: Vec<u8>,
    err: Vec<u8>,
}

/// This program. On Linux it is the one that runs, also when another version has taken its place in the middle of a
/// build.
fn itself() -> io::Result<PathBuf> {
    if cfg!(target_os = "linux") { Ok(PathBuf::from("/proc/self/exe")) } else { std::env::current_exe() }
}

/// Runs `request` in a worker with `limits`. What its functions print goes to the standard error.
///
/// # Errors
///
/// The first function without a result, or why the worker gave no answer.
pub fn evaluate(request: &Request, limits: Limits) -> Answer {
    match ended(request, limits) {
        Ok(Some((status, written))) => answer(&written, status),
        Ok(None) => broken(Reason::TimedOut(limits.time)),
        Err(error) => broken(Reason::Broken(format!("its process does not start: {error}"))),
    }
}

fn broken(reason: Reason) -> Answer {
    Err(Failure { function: None, reason })
}

/// How the worker ended and what it wrote; none when its time ended first.
fn ended(request: &Request, limits: Limits) -> io::Result<Option<(ExitStatus, Written)>> {
    let mut child = Command::new(itself()?)
        .arg(WORKER)
        .arg(limits.memory.to_string())
        .arg(limits.time.as_millis().to_string())
        // The variables of the person would change the results.
        .env_clear()
        .env("TZ", "UTC")
        .current_dir(&request.world.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let written = reading(&mut child, limits.memory);
    if let Some(mut input) = child.stdin.take() {
        // A worker that ended before it read all has an answer that says why.
        let _ = input.write_all(&request.encode());
    }
    let Ok(written) = written.recv_timeout(limits.time + GRACE) else {
        child.kill()?;
        child.wait()?;
        return Ok(None);
    };
    Ok(Some((child.wait()?, written)))
}

/// The first `limit` bytes of `from`, which is read until its end.
fn first(mut from: impl Read, limit: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    // What was read before an error is all there is.
    let _ = from.by_ref().take(limit).read_to_end(&mut bytes).and_then(|_| io::copy(&mut from, &mut io::sink()));
    bytes
}

/// Reads what `child` writes in both outputs at once, so that neither fills up. Its answer has at most `answered`
/// bytes.
fn reading(child: &mut Child, answered: u64) -> Receiver<Written> {
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let (send, receive) = channel();
    thread::spawn(move || {
        let err = thread::spawn(move || err.map(|err| first(err, PRINTED)).unwrap_or_default());
        let out = out.map(|out| first(out, answered)).unwrap_or_default();
        // Nobody waits for it when the time ended.
        let _ = send.send(Written { out, err: err.join().unwrap_or_default() });
    });
    receive
}

/// The answer of a worker that ended with `status`.
fn answer(written: &Written, status: ExitStatus) -> Answer {
    let given = status.success().then(|| answer_of(&written.out)).flatten();
    let answer = given.unwrap_or_else(|| {
        if let Some(denied) = confine::denied_in(status) {
            return broken(reason(denied));
        }
        let said = String::from_utf8_lossy(&written.err);
        let last: Vec<&str> = said.lines().rev().take(LINES_TOLD).collect();
        let last: Vec<&str> = last.into_iter().rev().collect();
        broken(Reason::Broken(format!("{status}\n{}", last.join("\n")).trim_end().to_owned()))
    });
    let mut err = io::stderr().lock();
    // A reader that is gone reads nothing.
    let _ = err.write_all(&written.err);
    if written.err.len() as u64 == PRINTED {
        let _ = writeln!(err, "\nrt: the functions of `comptime` printed more, which is not shown");
    }
    answer
}

/// The worker: reads a request from the standard input, writes the answer and ends.
pub fn work(given: &[String]) -> ! {
    let number = |at: usize| given.get(at).and_then(|text| text.parse::<u64>().ok());
    let mut bytes = Vec::new();
    let read = io::stdin().read_to_end(&mut bytes);
    let (Some(memory), Some(time), Ok(_), Some(request)) = (number(0), number(1), read, Request::decode(&bytes)) else {
        stop(Reason::Broken("it was not started by a build".to_owned()));
    };
    let (files, folders) = declared_paths(&request.world);
    if let Err(lack) = confine(&Allowed { files, folders, memory }, denied) {
        stop(Reason::Unconfined(lack));
    }
    let time = Duration::from_millis(time);
    let clock = thread::Builder::new().spawn(move || {
        thread::sleep(time);
        stop(Reason::TimedOut(time));
    });
    // The threads start with their stacks, so without them it is the memory that is short.
    let Ok(answer) = clock.and_then(|_| try_deep(|| run(request, &Cranelift))) else { stop(Reason::Memory) };
    // Without a build that reads there is nobody to tell.
    let _ = give(&answer);
    std::process::exit(0)
}

fn denied(denied: confine::Denied) -> ! {
    stop(reason(denied))
}

fn reason(denied: confine::Denied) -> Reason {
    Reason::Denied(match denied {
        confine::Denied::Network => Denied::Network,
        confine::Denied::Process => Denied::Process,
        confine::Denied::Write => Denied::Write,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::os::unix::process::ExitStatusExt as _;

    use super::*;

    #[test]
    fn a_worker_that_the_kernel_ended_tried_to_start_a_process() {
        let reason = |signal| {
            let written = Written { out: Vec::new(), err: b"one\ntwo".to_vec() };
            answer(&written, ExitStatus::from_raw(signal)).expect_err("no answer").reason
        };
        assert_eq!(reason(31), Reason::Denied(Denied::Process));
        assert!(matches!(reason(9), Reason::Broken(how) if how.contains("signal: 9") && how.ends_with("one\ntwo")));
    }

    #[test]
    fn a_worker_that_prints_without_an_end_fills_no_memory() {
        let mut printed = Cursor::new(vec![b'a'; 100_000]);
        assert_eq!(first(&mut printed, 10), [b'a'; 10]);
        // The rest is read too: a worker with a full pipe would wait until its time ends.
        assert_eq!(printed.position(), 100_000);
        assert_eq!(first(Cursor::new(b"all"), 10), b"all");
    }
}
