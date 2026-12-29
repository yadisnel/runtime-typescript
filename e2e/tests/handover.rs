//! A process that takes the place of another one without closing connections (054 FR-007).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const CLIENTS: usize = 10;
/// Each client asks 100 times for each second, so all of them ask 1,000.
const PERIOD: Duration = Duration::from_millis(10);
const HANDOVERS: usize = 3;
const PATIENCE: Duration = Duration::from_secs(10);

// covers 054/FR-007 054/SC-002
#[test]
fn no_request_fails_while_a_process_takes_the_place_of_another() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("lifecycle", &folder.join("handover"));
    let socket = std::env::temp_dir().join(format!("rt-e2e-handover-{}", std::process::id()));
    let command = || {
        let mut command = Command::new(&program);
        command.arg("--handover").arg(&socket);
        command
    };
    let mut server = Server::run(&mut command(), &[("RT_CORES", "2")]);
    let address = server.address;
    let start = Instant::now();
    while Client::connect(address).get("/_rt/health").status != 200 {
        assert!(start.elapsed() < PATIENCE, "it is never ready");
        thread::sleep(PERIOD);
    }
    let ends = AtomicBool::new(false);
    thread::scope(|scope| {
        let ask = |keeps: bool| {
            let mut kept: Option<Client> = None;
            while !ends.load(Ordering::Relaxed) {
                let begin = Instant::now();
                let mut client = kept.take().unwrap_or_else(|| Client::connect(address));
                let answer = client.get("/");
                assert_eq!(answer.status, 200, "{answer:?}");
                kept = Some(client).filter(|_| keeps && answer.header("connection") != Some("close"));
                thread::sleep(PERIOD.saturating_sub(begin.elapsed()));
            }
        };
        let clients: Vec<_> = (0..CLIENTS)
            .map(|at| {
                scope.spawn({
                    let ask = &ask;
                    move || ask(at % 2 == 0)
                })
            })
            .collect();
        for _ in 0..HANDOVERS {
            let next = Server::run_on(&mut command(), &[("RT_CORES", "2")], address);
            let ended = std::mem::replace(&mut server, next).ended();
            assert_eq!(ended.code, Some(0), "{}", ended.errors);
            assert!(ended.errors.contains("stopped core 1"));
        }
        ends.store(true, Ordering::Relaxed);
        for client in clients {
            client.join().expect("each request is answered");
        }
    });
    assert_eq!(server.stop().code, Some(0));
}
