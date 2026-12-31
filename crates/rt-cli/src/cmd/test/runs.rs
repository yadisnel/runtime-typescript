//! The processes of `rt test` and `rt bench`: one for each file, several at once, each ended when it is
//! silent for longer than its test may take.

use std::io::{self, BufRead as _, BufReader};
use std::os::unix::process::ExitStatusExt as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::results::End;

/// How long the lines of a process that has ended may take to come. Another process that it left may have its output open.
const LAST_LINES: Duration = Duration::from_millis(100);

/// What reads the lines of a process.
pub trait Reader {
    /// Reads a line that the process wrote, to the standard output or to the standard error.
    fn line(&mut self, line: &str);

    /// How long the process may take to write the next one.
    fn patience(&self) -> Duration;
}

/// Runs `command`, and gives how it ends.
///
/// # Errors
///
/// When the process does not start.
pub fn run(mut command: Command, reader: &mut dyn Reader) -> io::Result<End> {
    // One pipe for both keeps the order of what the process writes.
    let (output, input) = io::pipe()?;
    let mut child = command.stdin(Stdio::null()).stdout(input.try_clone()?).stderr(input).spawn()?;
    // It has the ends of the pipe where the process writes, which would never close.
    drop(command);
    let (sender, lines) = channel();
    // Nobody waits for this thread: what the process left running may keep the output open for ever.
    thread::spawn(move || {
        for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
            if sender.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                return;
            }
        }
    });
    follow(&mut child, &lines, reader)
}

fn follow(child: &mut Child, lines: &Receiver<String>, reader: &mut dyn Reader) -> io::Result<End> {
    let mut last = Instant::now();
    let mut end = None;
    loop {
        let left = reader.patience().saturating_sub(last.elapsed());
        match lines.recv_timeout(left.min(LAST_LINES)) {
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
                if let Some(status) = end {
                    return Ok(ended(status));
                }
                end = child.try_wait()?;
                if end.is_none() && left <= LAST_LINES {
                    child.kill()?;
                    child.wait()?;
                    return Ok(End::Silent);
                }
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
    use std::time::{Duration, Instant};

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

    fn shell(code: &str) -> (Vec<String>, End) {
        let mut lines = Lines(Vec::new());
        let mut command = Command::new("/bin/sh");
        command.args(["-c", code]);
        let end = run(command, &mut lines).expect("a shell");
        (lines.0, end)
    }

    #[test]
    fn the_lines_are_told_in_their_order_and_so_is_the_end() {
        let (lines, end) = shell("echo one; echo wrong >&2; printf two; exit 3");
        assert_eq!((lines.join(" ").as_str(), end), ("one wrong two", End::Code(3)));
        assert_eq!(shell("kill -9 $$").1, End::Signal(9));
    }

    #[test]
    fn a_silent_process_is_ended_and_so_is_one_that_never_stops_writing() {
        assert_eq!(shell("echo short; exec sleep 60").1, End::Silent);
        assert_eq!(shell("echo short; while :; do echo again; done").1, End::Silent);
    }

    #[test]
    fn a_process_that_leaves_another_one_with_its_output_ends_when_it_ends() {
        let start = Instant::now();
        assert_eq!(shell("echo one; sleep 30 & exit 3"), (vec!["one".to_owned()], End::Code(3)));
        assert_eq!(shell("echo short; sleep 30 & exec sleep 30").1, End::Silent);
        assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
    }

    #[test]
    fn the_results_are_in_the_order_of_the_items() {
        let items: Vec<u64> = (0..40).collect();
        assert_eq!(at_once(&items, 4, |item| item * 2), items.iter().map(|item| item * 2).collect::<Vec<_>>());
        assert_eq!(at_once(&[] as &[u64], 4, |item| *item), Vec::<u64>::new());
    }
}
