//! The thread that writes the entries of several cores.

use std::fs;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rt_std_log::flusher::{BUFFER, Flusher};
use rt_std_log::output::{LogFile, Output};

use crate::files::folder;

const WAIT: Duration = Duration::from_secs(20);

fn to_file(path: &Path) -> Output {
    Output::File(LogFile::open(path, None).expect("the file"))
}

/// Waits until the file at `path` has `text`.
fn wait_for(path: &Path, text: &str) {
    let start = Instant::now();
    while fs::read_to_string(path).expect("the file") != text {
        assert!(start.elapsed() < WAIT, "{} never has {text:?}", path.display());
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_entries_of_every_core_arrive_whole_and_in_their_order() {
    const CORES: usize = 4;
    const ENTRIES: usize = 5_000;
    let path = folder("cores").join("app.log");
    let flusher = Flusher::start(to_file(&path)).expect("a thread");
    let cores: Vec<_> = (0..CORES).map(|core| (core, flusher.core(BUFFER))).collect();
    let threads: Vec<_> = cores
        .into_iter()
        .map(|(core, mut log)| {
            thread::spawn(move || (0..ENTRIES).all(|entry| log.write(format!("{core} {entry}\n").as_bytes())))
        })
        .collect();
    for thread in threads {
        assert!(thread.join().expect("a core"), "an entry was dropped");
    }
    flusher.flush();
    let text = fs::read_to_string(&path).expect("the file");
    for core in 0..CORES {
        let of_core: Vec<&str> = text.lines().filter_map(|line| line.strip_prefix(&format!("{core} "))).collect();
        let expected: Vec<String> = (0..ENTRIES).map(|entry| entry.to_string()).collect();
        assert_eq!(of_core, expected);
    }
    assert_eq!((flusher.dropped(), flusher.failed()), (0, 0));
}

#[test]
fn an_entry_wakes_the_thread_without_a_flush() {
    let path = folder("wakes").join("app.log");
    let flusher = Flusher::start(to_file(&path)).expect("a thread");
    let mut log = flusher.core(BUFFER);
    let mut expected = String::new();
    for entry in ["one\n", "two\n", "three\n"] {
        assert!(log.write(entry.as_bytes()));
        expected.push_str(entry);
        wait_for(&path, &expected);
        // Long enough for the thread to go to sleep.
        thread::sleep(Duration::from_millis(30));
    }
}

#[test]
fn the_entries_before_a_new_output_go_to_the_old_one() {
    let folder = folder("outputs");
    let (old, new) = (folder.join("old.log"), folder.join("new.log"));
    let flusher = Flusher::start(to_file(&old)).expect("a thread");
    let mut log = flusher.core(BUFFER);
    assert!(log.write(b"before\n"));
    flusher.set_output(to_file(&new));
    assert!(log.write(b"after\n"));
    drop(flusher);
    assert_eq!(fs::read_to_string(old).expect("the file"), "before\n");
    assert_eq!(fs::read_to_string(new).expect("what is written when the thread ends"), "after\n");
}

#[test]
fn what_does_not_fit_is_counted() {
    let path = folder("full").join("app.log");
    let flusher = Flusher::start(to_file(&path)).expect("a thread");
    let mut log = flusher.core(64);
    assert!(!log.write(&[b'x'; 100]));
    flusher.flush();
    assert_eq!(flusher.dropped(), 1);
    assert_eq!(fs::read_to_string(path).expect("the file"), "");
}

#[test]
fn the_entry_that_ends_the_process_goes_after_those_of_every_core() {
    let path = folder("last").join("app.log");
    let flusher = Flusher::start(to_file(&path)).expect("a thread");
    let (mut first, mut second) = (flusher.core(BUFFER), flusher.core(BUFFER));
    assert!(second.write(b"two\n") && first.write(b"one\n"));
    flusher.end_with(b"the end\n");
    assert!(first.write(b"late\n"));
    flusher.end_with(b"another end\n");
    flusher.flush();
    drop(flusher);
    let text = fs::read_to_string(path).expect("the file");
    let mut lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.pop(), Some("the end"));
    lines.sort_unstable();
    assert_eq!(lines, ["one", "two"]);
}

/// The most bytes that a pipe keeps for who does not read it, many times over.
const MORE_THAN_A_PIPE: usize = 1 << 20;

#[test]
fn a_core_does_not_wait_for_an_output_that_is_slow() {
    let (mut reader, writer) = std::io::pipe().expect("a pipe");
    let path = format!("/dev/fd/{}", writer.as_raw_fd());
    let output = Output::File(LogFile::open(Path::new(&path), None).expect("the pipe"));
    let flusher = Flusher::start(output).expect("a thread");
    let mut first = flusher.core(4 * MORE_THAN_A_PIPE);
    assert!(first.write(&vec![b'a'; MORE_THAN_A_PIPE]));
    // The thread is in the middle of its write once the pipe has something.
    let mut some = [0];
    reader.read_exact(&mut some).expect("the first byte");
    let (told, tells) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            let is_taken = flusher.core(64).write(b"b");
            told.send((is_taken, flusher.dropped())).expect("who waits");
        });
        let early = tells.recv_timeout(Duration::from_secs(5));
        let mut rest = vec![0; MORE_THAN_A_PIPE];
        reader.read_exact(&mut rest).expect("what the two cores wrote");
        assert_eq!(early, Ok((true, 0)), "the second core waited for the output");
        assert_eq!(rest.last(), Some(&b'b'));
    });
}
