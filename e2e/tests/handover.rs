//! A process that takes the place of another one without closing connections.

#![cfg(target_os = "linux")]

use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const CLIENTS: usize = 10;
/// The requests of all the clients in a second, at least.
const RATE: f64 = 1_000.0;
/// When each client asks again. It is a little less than what the rate needs.
const PERIOD: Duration = Duration::from_millis(9);
/// How long a process serves alone between two others.
const ALONE: Duration = Duration::from_millis(500);
const HANDOVERS: usize = 3;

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
    let ends = AtomicBool::new(false);
    let ask = |keeps: bool| {
        let mut kept: Option<Client> = None;
        // By a clock of its own: a request that is late does not put off the next ones.
        let mut turn = Instant::now();
        let mut count = 0_u32;
        while !ends.load(Ordering::Relaxed) {
            let mut client = kept.take().unwrap_or_else(|| Client::connect(address));
            let answer = client.get("/");
            assert_eq!(answer.status, 200, "{answer:?}");
            kept = (keeps && answer.header("connection") != Some("close")).then_some(client);
            count += 1;
            turn += PERIOD;
            thread::sleep(turn.saturating_duration_since(Instant::now()));
        }
        count
    };
    let begin = Instant::now();
    thread::scope(|scope| {
        let clients: Vec<_> = (0..CLIENTS)
            .map(|at| {
                scope.spawn({
                    let ask = &ask;
                    move || ask(at % 2 == 0)
                })
            })
            .collect();
        for _ in 0..HANDOVERS {
            thread::sleep(ALONE);
            let next = Server::run_on(&mut command(), &[("RT_CORES", "2")], address);
            let ended = std::mem::replace(&mut server, next).ended();
            assert_eq!(ended.code, Some(0), "{}", ended.errors);
            assert!(ended.errors.contains("stopped core 1"));
        }
        ends.store(true, Ordering::Relaxed);
        let counts = clients.into_iter().map(|client| client.join().expect("each request is answered"));
        let rate = f64::from(counts.sum::<u32>()) / begin.elapsed().as_secs_f64();
        assert!(rate >= RATE, "{rate:.0} requests per second");
    });
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn a_service_goes_on_with_the_process_that_takes_the_place() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("lifecycle", &folder.join("handover-service"));
    let place = |name: &str| std::env::temp_dir().join(format!("rt-e2e-{name}-{}", std::process::id()));
    let (socket, service) = (place("service"), place("notify"));
    let manager = UnixDatagram::bind(&service).expect("a socket");
    manager.set_read_timeout(Some(Duration::from_secs(10))).expect("a limit");
    let told = || {
        let mut state = [0; 64];
        let length = manager.recv(&mut state).expect("a state");
        String::from_utf8_lossy(&state[..length]).into_owned()
    };
    let command = || {
        let mut command = Command::new(&program);
        command.arg("--handover").arg(&socket);
        command
    };
    // The number is of the command that started both, as in the reload of a service.
    let variables = [
        ("RT_CORES", "1"),
        ("NOTIFY_SOCKET", service.to_str().expect("a text")),
        ("WATCHDOG_USEC", "200000"),
        ("WATCHDOG_PID", "1"),
    ];
    let first = Server::run(&mut command(), &variables);
    assert_eq!(told(), "READY=1");
    let second = Server::run_on(&mut command(), &variables, first.address);
    assert_eq!(told(), format!("MAINPID={}", second.id()));
    assert_eq!([told(), told(), told()], ["READY=1", "WATCHDOG=1", "WATCHDOG=1"]);
    assert_eq!(first.ended().code, Some(0));
    assert_eq!(second.stop().code, Some(0));
    std::fs::remove_file(&service).expect("removed");
}
