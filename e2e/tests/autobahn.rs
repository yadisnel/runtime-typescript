//! The test suite of Autobahn, which says whether both sides of a WebSocket follow RFC 6455 and RFC 7692 (035 FR-002). Its
//! two halves are services of `compose.yaml`, which find this machine as `site.test`.

#![cfg(target_os = "linux")]

use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::Toolchain;

/// Where the suite looks for the server: the address of `autobahn/client.json`.
const SERVED_PORT: u16 = 9300;
/// What the suite takes for every case.
const PATIENCE: Duration = Duration::from_mins(30);
const STEP: Duration = Duration::from_millis(500);
/// How many cases the suite has: fewer would be a run that ended before its time.
const CASES: usize = 517;
/// The verdicts of a case that follows the protocol. Those of the last two are cases where it leaves both ways open.
const RIGHT: [&str; 3] = ["OK", "NON-STRICT", "INFORMATIONAL"];

static PROGRAM: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).program("fuzzed", &folder.join("fuzzed"))
});

fn started(port: u16) -> Server {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    Server::run_on(&mut Command::new(&*PROGRAM), &[("RT_CORES", "2")], address)
}

/// Checks the lines of the cases: the number of each one and what the suite says of it.
fn check(cases: &str) {
    let is_wrong = |line: &&str| line.split(' ').skip(1).any(|verdict| !RIGHT.contains(&verdict));
    let wrong: Vec<&str> = cases.lines().filter(is_wrong).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(cases.lines().count(), CASES);
}

/// What `stream` answers at `path`, which takes long.
fn body(stream: TcpStream, path: &str) -> String {
    stream.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
    let answer = Client::over(stream).get(path);
    assert_eq!(answer.status, 200, "{}", answer.body);
    answer.body
}

/// The report of the suite once it is there.
fn report() -> String {
    let start = Instant::now();
    loop {
        let address = "autobahn-client:8080".to_socket_addrs().ok().and_then(|mut all| all.next());
        if let Some(stream) = address.and_then(|address| TcpStream::connect(address).ok()) {
            return body(stream, "/cases");
        }
        assert!(start.elapsed() < PATIENCE, "the suite has no report");
        thread::sleep(STEP);
    }
}

// covers 035/FR-002, 035/SC-001
#[test]
fn a_server_passes_every_case() {
    let _server = started(SERVED_PORT);
    check(&report());
}

// covers 035/FR-002, 035/SC-001
#[test]
fn a_client_passes_every_case() {
    let server = started(free_port());
    let stream = TcpStream::connect(server.address).expect("the server takes the connection");
    check(&body(stream, "/cases?server=ws://autobahn-server:9001"));
}
