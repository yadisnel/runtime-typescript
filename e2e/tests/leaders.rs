//! The scheduled jobs with each `jobs.leader`: alone, and between the processes that share PostgreSQL, Redis or
//! NATS of `compose.yaml`. The job runs every minute, so each test takes some of them, except in the day of a clock that
//! the test moves.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder};

static TOOLCHAIN: LazyLock<Toolchain> =
    LazyLock::new(|| Toolchain::install(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("leaders")));

/// More than a minute until the next run, and the 15 s after which a process takes the run of another.
const PATIENCE: Duration = Duration::from_secs(100);
/// After this time without a process, some run is over a minute late, which is missed.
const ABSENCE: Duration = Duration::from_secs(125);

/// The seconds between two runs of the job of the day, and how many of them the day has.
const EVERY: u64 = 300;
const RUNS: u64 = 24 * 3600 / EVERY;
/// The seconds that the clock of the day goes on while a process looks at the runs of others, which it does each 5 s.
const LOOK: u64 = 5;

/// The processes that share the runs.
const REPLICAS: [&str; 3] = ["one", "two", "three"];

/// Where a replica has its program.
const PROGRAM: &str = "dist/led";

/// The program with a leader, and what its processes need to find it.
struct Led {
    leader: &'static str,
    variables: &'static [(&'static str, &'static str)],
    folder: PathBuf,
}

impl Led {
    fn new(leader: &'static str, variables: &'static [(&'static str, &'static str)]) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("leaders").join(leader);
        let settings = format!("\n[jobs]\nleader = \"{leader}\"\ncatch_up = \"latest\"\n");
        let program = TOOLCHAIN.program_set("led", &folder.join("one"), &settings);
        assert!(program.ends_with(PROGRAM), "{}", program.display());
        for replica in &REPLICAS[1..] {
            copy_folder(&folder.join(REPLICAS[0]), &folder.join(replica));
        }
        Self { leader, variables, folder }
    }

    /// The folder of one of its replicas.
    fn replica(&self, name: &str) -> PathBuf {
        self.folder.join(name).join("led")
    }

    fn start(&self, name: &str, more: &[(&str, &str)]) -> Server {
        let folder = self.replica(name);
        let variables = [&[("RT_CORES", "2")], self.variables, more].concat();
        Server::run(Command::new(folder.join(PROGRAM)).current_dir(&folder), &variables)
    }

    /// What `rt jobs` prints in the folder of a replica.
    fn jobs(&self, name: &str, arguments: &[&str]) -> String {
        let mut command = TOOLCHAIN.rt();
        let output = command.arg("jobs").args(arguments).current_dir(self.replica(name)).output().expect("rt runs");
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{}: {arguments:?}: {error}", self.leader);
        String::from_utf8(output.stdout).expect("a text")
    }
}

fn seen(server: &Server) -> Vec<String> {
    Client::connect(server.address).get("/seen").body.lines().map(str::to_owned).collect()
}

/// Waits until one of `servers` has begun a run, and gives its place and the run.
fn first_run(servers: &[&Server]) -> (usize, String) {
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        for (place, server) in servers.iter().enumerate() {
            if let Some(run) = seen(server).first() {
                return (place, run.clone());
            }
        }
        sleep(Duration::from_millis(100));
    }
    panic!("no run in {PATIENCE:?}");
}

/// The record of the run is in the server, in the page of the jobs and in the command; a run that is asked for has one too.
fn is_recorded(led: &Led, name: &str, server: &Server, run: &str) {
    let (scheduled_at, _) = run.split_once(' ').expect("the time and the attempt");
    let start = Instant::now();
    let has_ended = || led.jobs(name, &["history", "tick", "--json"]).contains(scheduled_at);
    while !has_ended() {
        assert!(start.elapsed() < PATIENCE, "{}: no record of {run}", led.leader);
        sleep(Duration::from_millis(200));
    }
    let page = Client::connect(server.address).get("/_rt/jobs").body;
    assert!(page.contains("\"name\":\"tick\"") && !page.contains("\"last\":null"), "{}: {page}", led.leader);
    assert!(led.jobs(name, &["list"]).contains("* * * * *"), "{}", led.leader);
    let asked = led.jobs(name, &["run", "tick", "--json"]);
    assert!(asked.contains("\"result\":\"done\""), "{}: {asked}", led.leader);
}

/// Nobody runs the job for a while; the process that comes then does the last run that was missed.
fn a_missed_run_is_done(led: &Led, name: &str, server: Server) {
    let before = seen(&server);
    assert_eq!(server.stop().code, Some(0), "{}", led.leader);
    sleep(ABSENCE);
    let next = led.start(name, &[]);
    let start = Instant::now();
    let (_, run) = first_run(&[&next]);
    // The next run of the schedule could be a minute away.
    assert!(start.elapsed() < Duration::from_secs(10) && !before.contains(&run), "{}: {run}", led.leader);
    assert_eq!(next.stop().code, Some(0), "{}", led.leader);
}

/// Three processes: one takes the run, and when it stops without its end one of the others does it.
fn between_three(led: &Led) {
    let mut servers: Vec<(&str, Server)> =
        REPLICAS.into_iter().map(|name| (name, led.start(name, &[("STUCK", "1")]))).collect();
    let (place, run) = first_run(&servers.iter().map(|(_, server)| server).collect::<Vec<_>>());
    let (_, holder) = servers.remove(place);
    // The others have looked at the run by now, and they do not begin it.
    sleep(Duration::from_secs(7));
    assert_eq!(seen(&holder), std::slice::from_ref(&run), "{}", led.leader);
    for (name, waiting) in &servers {
        assert_eq!(seen(waiting), Vec::<String>::new(), "{}: {name}", led.leader);
        assert_eq!(Client::connect(waiting.address).get("/free").status, 200);
    }
    // The run does not end in the time of `shutdown.drain`, so it is left to the other processes.
    holder.signal("TERM");
    let _ = holder.ended();
    let (place, again) = first_run(&servers.iter().map(|(_, server)| server).collect::<Vec<_>>());
    assert_eq!(again, run, "{}", led.leader);
    let (name, next) = servers.remove(place);
    is_recorded(led, name, &next, &run);
    let (_, last) = servers.remove(0);
    assert!(!seen(&last).contains(&run), "{}: two processes did {run}", led.leader);
    assert_eq!(last.stop().code, Some(0), "{}", led.leader);
    a_missed_run_is_done(led, name, next);
}

/// Puts the clock of each process at `time`.
fn set_clocks(servers: &[Server], time: u64) {
    for server in servers {
        assert_eq!(Client::connect(server.address).get(&format!("/clock?to={time}")).status, 200);
    }
}

/// The runs of the processes, in the order of their times.
fn all_seen(servers: &[Server]) -> Vec<String> {
    let mut all: Vec<String> = servers.iter().flat_map(seen).collect();
    all.sort_unstable();
    all
}

fn is_busy(server: &Server) -> bool {
    !Client::connect(server.address).get("/_rt/jobs").body.contains("\"running\":0")
}

/// Moves the clocks from the time of a run, which `all_seen` has last, until no process does it or waits for it.
fn settle(led: &Led, servers: &[Server], time: u64) {
    // Its process writes the end in the server first. With the clocks going on, a slow answer of the server would be 15 s
    // without a word, after which another process does the run.
    let last = all_seen(servers).pop();
    let begins = Instant::now();
    while servers.iter().any(|server| seen(server).last() == last.as_ref() && is_busy(server)) {
        assert!(begins.elapsed() < PATIENCE, "{}: the run of {time} does not end", led.leader);
        sleep(Duration::from_millis(5));
    }
    let mut now = time;
    while servers.iter().any(is_busy) {
        now += LOOK;
        assert!(now < time + EVERY, "{}: the run of {time} does not end", led.leader);
        set_clocks(servers, now);
        // The server that they share answers in its own time.
        sleep(Duration::from_millis(20));
    }
}

/// A day of three processes whose clocks the test moves: each time of the schedule has one run.
fn a_day(led: &Led) {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).expect("a time after the epoch").as_secs();
    let first = now - now % EVERY;
    // The server may have the runs of another day.
    let (job, start) = (format!("day-{now}"), (first - 1).to_string());
    let variables = [("RT_CORES", "1"), ("JOB", &*job), ("START", &*start)];
    let servers = REPLICAS.map(|name| led.start(name, &variables));
    // Each process has read the state of the job when its clock wakes it up.
    sleep(Duration::from_secs(2));
    for run in 0..RUNS {
        let time = first + run * EVERY;
        set_clocks(&servers, time);
        let begins = Instant::now();
        while all_seen(&servers).len() as u64 <= run {
            assert!(begins.elapsed() < PATIENCE, "{}: no run at {time}", led.leader);
            sleep(Duration::from_millis(5));
        }
        settle(led, &servers, time);
    }
    let runs = all_seen(&servers);
    let mut times = runs.clone();
    times.dedup();
    assert_eq!((runs.len() as u64, times.len() as u64), (RUNS, RUNS), "{}: {runs:?}", led.leader);
    assert!(runs.iter().all(|run| run.ends_with(" 1")), "{}: {runs:?}", led.leader);
    for server in servers {
        assert_eq!(server.stop().code, Some(0), "{}", led.leader);
    }
}

/// What the processes that share a server do with the runs.
fn shared(led: &Led) {
    a_day(led);
    between_three(led);
}

#[test]
fn a_process_alone_does_the_runs_of_its_jobs() {
    let led = Led::new("local", &[]);
    let server = led.start("one", &[]);
    let (_, run) = first_run(&[&server]);
    is_recorded(&led, "one", &server, &run);
    a_missed_run_is_done(&led, "one", server);
}

#[test]
fn the_processes_of_a_database_share_the_runs() {
    shared(&Led::new("database", &[("DATABASE_URL", "postgres://postgres:test@postgres:5432/postgres")]));
}

#[test]
fn the_processes_of_redis_share_the_runs() {
    shared(&Led::new("redis", &[("REDIS_URL", "redis://redis:6379")]));
}

#[test]
fn the_processes_of_nats_share_the_runs() {
    shared(&Led::new("nats", &[("NATS_URL", "nats://nats:4222")]));
}
