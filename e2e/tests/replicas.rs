//! A day of a job of every five minutes between three processes that share the Redis of `compose.yaml`. The clock of
//! each one is moved by its test, and the three move together.

#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use rt_e2e::toolchain::{Toolchain, copy_folder, root};

const REPLICAS: usize = 3;
/// The runs of a day, and the seconds between two of them.
const RUNS: usize = 288;
const PERIOD: usize = 300;
/// What the processes have to say to their server after a run and before their clocks move.
const SETTLED: Duration = Duration::from_millis(40);
/// How long a turn waits for the three processes and for its run.
const PATIENCE: Duration = Duration::from_secs(60);

/// What the processes have told.
#[derive(Debug, Default)]
struct Told {
    /// How many have asked for each turn.
    turns: BTreeMap<String, usize>,
    /// The runs, by their time, with how many times each one was done.
    runs: BTreeMap<usize, usize>,
}

#[derive(Debug, Default)]
struct Harness {
    told: Mutex<Told>,
    changed: Condvar,
}

impl Harness {
    fn listen() -> (Arc<Self>, SocketAddr) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
        let address = listener.local_addr().expect("the address of a listener");
        let harness = Arc::new(Self::default());
        let shared = Arc::clone(&harness);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&shared);
                thread::spawn(move || shared.talk(stream));
            }
        });
        (harness, address)
    }

    /// Answers the requests of a connection: those of a process come one after another.
    fn talk(&self, stream: TcpStream) {
        let mut stream = BufReader::new(stream);
        while let Some(path) = path_of(&mut stream) {
            self.note(&path);
            let answer = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok";
            if stream.get_mut().write_all(answer).is_err() {
                return;
            }
        }
    }

    /// Keeps what a process tells; a turn waits for the others.
    fn note(&self, path: &str) {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(run) = path.strip_prefix("/ran/") {
            let time = run.split('/').next().and_then(|time| time.parse().ok()).expect("the time of a run");
            *told.runs.entry(time).or_default() += 1;
            self.changed.notify_all();
            return;
        }
        *told.turns.entry(path.to_owned()).or_default() += 1;
        self.changed.notify_all();
        // The turn of a run waits for the run too. When one does not come, the test says at its end which.
        let wanted = path.strip_prefix("/run/").map_or(0, |run| run.parse().expect("the number of a run"));
        let lacks = |told: &mut Told| told.turns[path] < REPLICAS || told.runs.len() < wanted;
        drop(self.changed.wait_timeout_while(told, PATIENCE, lacks));
        thread::sleep(SETTLED);
    }
}

/// The path of the next request, which has no body.
fn path_of(stream: &mut BufReader<TcpStream>) -> Option<String> {
    let mut first = String::new();
    stream.read_line(&mut first).ok().filter(|length| *length > 0)?;
    let mut line = String::new();
    while line != "\r\n" {
        line.clear();
        stream.read_line(&mut line).ok().filter(|length| *length > 0)?;
    }
    first.split(' ').nth(1).map(str::to_owned)
}

#[test]
fn three_processes_do_each_run_of_a_day_once() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("replicas");
    let toolchain = Toolchain::install(&folder);
    let (harness, address) = Harness::listen();
    // The state of the job stays in the server, so each run of this test has a job of its own.
    let job = format!("day-{}-{}", std::process::id(), address.port());
    let processes: Vec<_> = (0..REPLICAS)
        .map(|replica| {
            let project = folder.join(replica.to_string());
            copy_folder(&root().join("e2e/programs/replicas"), &project);
            let mut command = toolchain.rt();
            command.arg("test").current_dir(project).env("REDIS_URL", "redis://redis:6379").env("JOB", &job);
            command.env("HARNESS", format!("http://{address}")).stdout(Stdio::piped()).stderr(Stdio::piped());
            command.spawn().expect("rt runs")
        })
        .collect();
    for process in processes {
        let ran = process.wait_with_output().expect("rt ends");
        let text = [ran.stdout, ran.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
        assert!(ran.status.success() && text.contains("1 passed"), "{text}");
    }
    let told = harness.told.lock().unwrap_or_else(PoisonError::into_inner);
    let repeated: Vec<_> = told.runs.iter().filter(|(_, times)| **times != 1).collect();
    assert!(repeated.is_empty(), "{repeated:?}");
    assert_eq!(told.runs.len(), RUNS);
    let times: Vec<usize> = told.runs.keys().copied().collect();
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] == PERIOD), "{times:?}");
}
