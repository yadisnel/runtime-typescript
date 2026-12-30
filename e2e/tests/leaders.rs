//! The scheduled jobs with each `jobs.leader` (044 SC-008): alone, and between the processes that share PostgreSQL, Redis or
//! NATS of `compose.yaml`. The job runs every minute, so each test takes some of them.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::thread::sleep;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder};

static TOOLCHAIN: LazyLock<Toolchain> =
    LazyLock::new(|| Toolchain::install(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("leaders")));

/// More than a minute until the next run, and the 15 s after which a process takes the run of another.
const PATIENCE: Duration = Duration::from_secs(100);
/// After this time without a process, some run is over a minute late, which is missed.
const ABSENCE: Duration = Duration::from_secs(125);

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
        copy_folder(&folder.join("one"), &folder.join("other"));
        Self { leader, variables, folder }
    }

    /// The folder of one of its two replicas.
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

/// Two processes: one takes the run, and when it stops without its end the other one does it.
fn between_two(led: &Led) {
    let stuck = [("STUCK", "1")];
    let (one, other) = (led.start("one", &stuck), led.start("other", &stuck));
    let (place, run) = first_run(&[&one, &other]);
    let (holder, waiting, name) = if place == 0 { (one, other, "other") } else { (other, one, "one") };
    // The other one has looked at the run by now, and it does not begin it.
    sleep(Duration::from_secs(7));
    assert_eq!((seen(&holder), seen(&waiting)), (vec![run.clone()], vec![]), "{}", led.leader);
    assert_eq!(Client::connect(waiting.address).get("/free").status, 200);
    // The run does not end in the time of `shutdown.drain`, so it is left to the other process.
    holder.signal("TERM");
    let _ = holder.ended();
    assert_eq!(first_run(&[&waiting]).1, run, "{}", led.leader);
    is_recorded(led, name, &waiting, &run);
    a_missed_run_is_done(led, name, waiting);
}

// covers 044/FR-020, 044/FR-021, 044/FR-022, 044/SC-008
#[test]
fn a_process_alone_does_the_runs_of_its_jobs() {
    let led = Led::new("local", &[]);
    let server = led.start("one", &[]);
    let (_, run) = first_run(&[&server]);
    is_recorded(&led, "one", &server, &run);
    a_missed_run_is_done(&led, "one", server);
}

// covers 044/FR-020, 044/FR-021, 044/FR-022, 044/FR-023, 044/SC-008
#[test]
fn the_processes_of_a_database_share_the_runs() {
    between_two(&Led::new("database", &[("DATABASE_URL", "postgres://postgres:test@postgres:5432/postgres")]));
}

// covers 044/FR-020, 044/FR-021, 044/FR-022, 044/FR-023, 044/SC-008
#[test]
fn the_processes_of_redis_share_the_runs() {
    between_two(&Led::new("redis", &[("REDIS_URL", "redis://redis:6379")]));
}

// covers 044/FR-020, 044/FR-021, 044/FR-022, 044/FR-023, 044/SC-008
#[test]
fn the_processes_of_nats_share_the_runs() {
    between_two(&Led::new("nats", &[("NATS_URL", "nats://nats:4222")]));
}
