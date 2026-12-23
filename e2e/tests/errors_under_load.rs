//! The requests of a server while others throw (005 SC-004). The threshold needs an idle machine and a release build of
//! the runtime, which `Toolchain::install` makes.

#![cfg(target_os = "linux")]

use std::net::SocketAddr;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const CONNECTIONS: usize = 16;
const ROUND: Duration = Duration::from_secs(2);
/// Rounds of each load, one after the other, after one of each that does not count.
const ROUNDS: usize = 5;
/// One request in this many throws.
const THROWING: usize = 10;
/// The part of the throughput that the others keep.
const KEPT: f64 = 0.95;

/// The requests for each second that end well, in a round where one of each `THROWING` asks for `other`.
fn throughput(address: SocketAddr, other: &'static str, status: u16) -> f64 {
    let connection = move || {
        let mut client = Client::connect(address);
        let start = Instant::now();
        let mut answered = 0_u32;
        while start.elapsed() < ROUND {
            assert_eq!(client.get(other).status, status);
            for _ in 1..THROWING {
                assert_eq!(client.get("/").status, 200);
                answered += 1;
            }
        }
        f64::from(answered) / start.elapsed().as_secs_f64()
    };
    let connections: Vec<_> = (0..CONNECTIONS).map(|_| thread::spawn(connection)).collect();
    connections.into_iter().map(|thread| thread.join().expect("each request is answered")).sum()
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

// covers 005/SC-004
#[test]
fn the_requests_that_do_not_throw_keep_their_throughput() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("uncaught", &folder.join("load"));
    let server = Server::start(&program, &[("RT_CORES", "2")]);
    let round = || (throughput(server.address, "/", 200), throughput(server.address, "/throws", 500));
    round();
    let (calm, mixed): (Vec<f64>, Vec<f64>) = (0..ROUNDS).map(|_| round()).unzip();
    let shown = format!("without errors {calm:.0?}, with them {mixed:.0?}");
    assert!(median(mixed) >= KEPT * median(calm), "{shown}");
    // Each core still answers.
    let mut clients: Vec<Client> = (0..CONNECTIONS).map(|_| Client::connect(server.address)).collect();
    assert!(clients.iter_mut().all(|client| client.get("/").status == 200));
    let ended = server.stop();
    assert_eq!(ended.code, Some(0));
    assert!(ended.errors.contains("TypeError: thrown by the handler"), "the log has the errors");
}
