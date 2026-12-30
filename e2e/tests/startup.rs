//! The start of a server (054 FR-002, FR-003): when it says that it is ready, and what stops it before.

#![cfg(target_os = "linux")]

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::Toolchain;

const PATIENCE: Duration = Duration::from_secs(10);
/// `START_MS` of the program.
const START: Duration = Duration::from_millis(400);
/// The longest start of an application without hooks, with the poll of the test.
const READY: Duration = Duration::from_millis(50);
const MEASURED: usize = 15;

fn program(name: &'static str) -> PathBuf {
    static TOOLCHAIN: OnceLock<Toolchain> = OnceLock::new();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    TOOLCHAIN.get_or_init(|| Toolchain::install(folder)).program(name, &folder.join("startup"))
}

/// Waits until the process is ready.
fn wait_until_ready(server: &Server) {
    let start = Instant::now();
    while Client::connect(server.address).get("/_rt/health").status != 200 {
        assert!(start.elapsed() < PATIENCE, "it is never ready");
        thread::sleep(Duration::from_millis(1));
    }
}

// covers 054/FR-001, 054/FR-002, 054/FR-012
#[test]
fn the_process_is_ready_after_its_hooks() {
    let begin = Instant::now();
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
    let server = Server::listening(&mut Command::new(program("lifecycle")), &[("RT_CORES", "2")], address);
    let mut client = Client::connect(server.address);
    let early = client.get("/_rt/health");
    assert_eq!((early.status, early.body.as_str()), (503, "starting\n"));
    assert_eq!(client.get("/_rt/live").status, 200);
    let refused = client.get("/");
    assert_eq!((refused.status, refused.header("retry-after")), (503, Some("1")));
    wait_until_ready(&server);
    assert!(begin.elapsed() >= START);
    let answer = client.get("/");
    assert_eq!(answer.status, 200);
    assert!(["core 0", "core 1"].contains(&answer.body.as_str()), "{}", answer.body);
}

// covers 054/FR-001
#[test]
fn a_reload_runs_its_hooks_and_the_process_goes_on() {
    let server = Server::start(&program("lifecycle"), &[("RT_CORES", "1")]);
    for _ in 0..2 {
        server.signal("HUP");
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(Client::connect(server.address).get("/").status, 200);
    let ended = server.stop();
    assert_eq!((ended.code, ended.errors.matches("reloaded").count()), (Some(0), 2), "{}", ended.errors);
}

// covers 054/FR-001, 054/FR-002
#[test]
fn a_wrong_configuration_starts_nothing() {
    let program = program("lifecycle");
    for (arguments, port, code, text) in [
        (&["--check-config"][..], "80", 0, ""),
        (&["--check-config"][..], "eighty", 78, "error: the variable PORT is 'eighty'"),
        (&[][..], "eighty", 78, "error: the variable PORT is 'eighty'"),
        (&["--handover"][..], "80", 78, "error: `--handover` needs the path of a socket"),
    ] {
        let output = Command::new(&program).args(arguments).env("PORT", port).output().expect("it runs");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(code), "{arguments:?} {port}: {errors}");
        assert!(errors.starts_with(text), "{errors}");
    }
}

// covers 054/FR-003, 054/SC-001
#[test]
fn a_server_is_soon_ready() {
    let program = program("dev");
    let start = || {
        let begin = Instant::now();
        let server = Server::start(&program, &[("RT_CORES", "2")]);
        let taken = begin.elapsed();
        drop(server);
        taken
    };
    start();
    let mut times: Vec<Duration> = (0..MEASURED).map(|_| start()).collect();
    times.sort();
    assert!(times[MEASURED / 2] < READY, "{times:?}");
}
