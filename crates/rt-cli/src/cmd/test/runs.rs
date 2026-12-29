//! The processes of `rt test` and `rt bench` (055 FR-002): one for each file, several at once, each ended when it is
//! silent for longer than its test may take.

use std::io::{self, BufRead as _, BufReader, Read as _};
use std::os::unix::process::ExitStatusExt as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::results::End;

/// What reads the lines of a process.
pub trait Reader {
    /// Reads a line of the standard output.
    fn line(&mut self, line: &str);

    /// How long the process may take to write the next one.
    fn patience(&self) -> Duration;
}

/// Runs `command`, and gives how it ends and what it writes to the standard error.
///
/// # Errors
///
/// When the process does not start.
pub fn run(mut command: Command, reader: &mut dyn Reader) -> io::Result<(End, String)> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    thread::scope(|scope| {
        let (sender, lines) = channel();
        scope.spawn(move || {
            for line in out.into_iter().flat_map(|out| BufReader::new(out).split(b'\n')).map_while(Result::ok) {
                if sender.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                    return;
                }
            }
        });
        let errors = scope.spawn(move || {
            let mut bytes = Vec::new();
            // What was read until a pipe breaks is what there is.
            let _ = err.map(|mut err| err.read_to_end(&mut bytes));
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let end = follow(&mut child, &lines, reader)?;
        Ok((end, errors.join().unwrap_or_default()))
    })
}

fn follow(child: &mut Child, lines: &Receiver<String>, reader: &mut dyn Reader) -> io::Result<End> {
    let mut last = Instant::now();
    loop {
        match lines.recv_timeout(reader.patience().saturating_sub(last.elapsed())) {
            Ok(line) => {
                let before = reader.patience();
                reader.line(&line);
                // A test that writes for ever has its limit too: only a record gives more time.
                if reader.patience() != before {
                    last = Instant::now();
                }
            }
            Err(RecvTimeoutError::Disconnected) => return child.wait().map(ended),
            Err(RecvTimeoutError::Timeout) => {
                child.kill()?;
                child.wait()?;
                return Ok(End::Silent);
            }
        }
    }
}

fn ended(status: ExitStatus) -> End {
    status.code().map_or_else(|| End::Signal(status.signal().unwrap_or_default()), End::Code)
}

/// Does `work` with each of `items` in `count` threads, and gives the results in the order of the items.
pub fn at_once<T: Sync, R: Send>(items: &[T], count: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let queue = Mutex::new(items.iter().enumerate());
    let next = || queue.lock().unwrap_or_else(PoisonError::into_inner).next();
    let mut done: Vec<(usize, R)> = thread::scope(|scope| {
        let turn = || {
            let mut done = Vec::new();
            while let Some((at, item)) = next() {
                done.push((at, work(item)));
            }
            done
        };
        let workers: Vec<_> = (0..count.clamp(1, items.len().max(1))).map(|_| scope.spawn(turn)).collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap_or_default()).collect()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}

/// The process of a file: the program with what it has to run.
#[must_use]
pub fn command(executable: &Path, folder: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(executable);
    command.args(arguments).current_dir(folder);
    command
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::time::Duration;

    use super::{Reader, at_once, run};
    use crate::cmd::test::results::End;

    /// Keeps the lines, and waits for 50 ms after one that says `short`.
    struct Lines(Vec<String>);

    impl Reader for Lines {
        fn line(&mut self, line: &str) {
            self.0.push(line.to_owned());
        }

        fn patience(&self) -> Duration {
            let is_short = self.0.iter().any(|line| line == "short");
            if is_short { Duration::from_millis(50) } else { Duration::from_secs(20) }
        }
    }

    fn shell(code: &str) -> (Vec<String>, End, String) {
        let mut lines = Lines(Vec::new());
        let mut command = Command::new("/bin/sh");
        command.args(["-c", code]);
        let (end, errors) = run(command, &mut lines).expect("a shell");
        (lines.0, end, errors)
    }

    #[test]
    fn the_lines_the_errors_and_the_end_are_told() {
        let (lines, end, errors) = shell("echo one; echo wrong >&2; printf two; exit 3");
        assert_eq!((lines, end, errors.as_str()), (vec!["one".to_owned(), "two".to_owned()], End::Code(3), "wrong\n"));
        assert_eq!(shell("kill -9 $$").1, End::Signal(9));
    }

    #[test]
    fn a_silent_process_is_ended_and_so_is_one_that_never_stops_writing() {
        assert_eq!(shell("echo short; exec sleep 60").1, End::Silent);
        assert_eq!(shell("echo short; while :; do echo again; done").1, End::Silent);
    }

    #[test]
    fn the_results_are_in_the_order_of_the_items() {
        let items: Vec<u64> = (0..40).collect();
        assert_eq!(at_once(&items, 4, |item| item * 2), items.iter().map(|item| item * 2).collect::<Vec<_>>());
        assert_eq!(at_once(&[] as &[u64], 4, |item| *item), Vec::<u64>::new());
    }
}
