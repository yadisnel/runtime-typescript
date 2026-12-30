//! The certificate that a server gets from an authority of ACME by itself (032 FR-008, FR-009), against the Pebble of
//! `compose.yaml`, which finds this machine as `site.test`.

#![cfg(target_os = "linux")]

use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::secured::Secured;
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::{Toolchain, done};
use rt_x509::Certificate;

const DOMAIN: &str = "site.test";
/// Where Pebble looks for the proofs of `tls-alpn-01`.
const PROVED_PORT: u16 = 5001;
/// The variable with the certificate that signs that of Pebble itself.
const PEBBLE_ROOT: &str = "PEBBLE_ROOT";
/// The base64 of 32 bytes.
const STORAGE_KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
/// More than a certificate takes, and than one of `pebble.json` lasts.
const PATIENCE: Duration = Duration::from_secs(120);
const STEP: Duration = Duration::from_millis(100);
/// The requests of SC-005: these clients, each with a request in each of these times.
const CLIENTS: u32 = 20;
const PAUSE: Duration = Duration::from_millis(20);
/// The least requests in a second that count as those of SC-005, since the clients also open connections.
const RATE: f64 = 900.0;
/// How many requests go in a connection: the next one has the certificate of its time.
const IN_A_CONNECTION: usize = 50;

/// The root that signs the certificates of this Pebble, which it makes when it starts.
fn root_of_the_authority(pebble: &str) -> Vec<Certificate> {
    let anchors = Certificate::from_pem_all(pebble).expect("the root of the server of Pebble");
    let stream = Secured::connect("pebble:15000", "pebble", &anchors).expect("the management of Pebble");
    let answer = Client::over(stream).get("/roots/0");
    Certificate::from_pem_all(&answer.body).expect("the root of the authority")
}

/// The certificate at `port` once `is_good` says so.
fn certificate(port: u16, anchors: &[Certificate], is_good: impl Fn(&Certificate) -> bool) -> Certificate {
    let start = Instant::now();
    loop {
        // Until the first one, the server signs its own, which the root does not know.
        let connected = Secured::connect(&format!("127.0.0.1:{port}"), DOMAIN, anchors);
        let error = match connected.map(|connection| connection.certificate()) {
            Ok(certificate) if is_good(&certificate) => return certificate,
            Ok(_) => "it is the one before".to_owned(),
            Err(error) => error.to_string(),
        };
        assert!(start.elapsed() < PATIENCE, "the server at {port} has no new certificate: {error}");
        thread::sleep(STEP);
    }
}

fn started(program: &Path, folder: &Path, port: u16) -> Server {
    let mut command = Command::new(program);
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let variables = [("RT_CORES", "2"), ("ACME_STORAGE_KEY", STORAGE_KEY)];
    Server::run_on(command.current_dir(folder), &variables, address)
}

/// Sends requests to `port` until `is_over`, and gives how many had their answer.
fn ask(port: u16, anchors: &[Certificate], is_over: &AtomicBool) -> u32 {
    let address = format!("127.0.0.1:{port}");
    let mut count = 0;
    let mut next = Instant::now();
    while !is_over.load(Ordering::Relaxed) {
        let stream = Secured::connect(&address, DOMAIN, anchors).expect("a connection for each client");
        let mut client = Client::over(stream);
        for _ in 0..IN_A_CONNECTION {
            assert_eq!(client.get("/").status, 200);
            count += 1;
            next += PAUSE;
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    }
    count
}

/// Waits for the renewal of `issued` in the two servers while clients ask the one at `port`, and gives the requests in a
/// second.
fn renewed_under_load(port: u16, anchors: &[Certificate], issued: &Certificate) -> f64 {
    let (is_over, count) = (AtomicBool::new(false), AtomicU32::new(0));
    let start = Instant::now();
    thread::scope(|scope| {
        for _ in 0..CLIENTS {
            scope.spawn(|| count.fetch_add(ask(port, anchors, &is_over), Ordering::Relaxed));
        }
        let renewed = scope.spawn(|| certificate(port, anchors, |found| found.serial != issued.serial)).join();
        // The clients end also when no certificate came.
        is_over.store(true, Ordering::Relaxed);
        let renewed = renewed.expect("a renewal");
        let shared = certificate(PROVED_PORT, anchors, |found| found.serial != issued.serial);
        assert_eq!(shared.serial, renewed.serial, "one of them renews it for both");
    });
    f64::from(count.into_inner()) / start.elapsed().as_secs_f64()
}

// covers 032/FR-008, 032/FR-009, 032/FR-012, 032/SC-004, 032/SC-005, 032/SC-006
#[test]
fn two_processes_get_a_certificate_and_renew_it_while_they_answer() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("certificates");
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let program = toolchain.program("certified", &place);
    let pebble = std::env::var(PEBBLE_ROOT).expect("scripts/test-services.sh gives the root of Pebble");
    let folder = place.join("run");
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of the run before");
    }
    fs::create_dir(&folder).expect("a folder");
    fs::write(folder.join("pebble.pem"), &pebble).expect("the root");
    let anchors = root_of_the_authority(&pebble);

    // The first one asks for the certificate, and the authority looks for the proof in the second one.
    let port = free_port();
    let first = started(&program, &folder, port);
    let second = started(&program, &folder, PROVED_PORT);
    let issued = certificate(port, &anchors, |_| true);
    assert_eq!(certificate(PROVED_PORT, &anchors, |_| true).serial, issued.serial, "they share it");

    let storage = folder.join("acme");
    for entry in fs::read_dir(&storage).expect("the storage") {
        let bytes = fs::read(entry.expect("a record").path()).expect("its bytes");
        assert!(!bytes.windows(11).any(|part| part == b"PRIVATE KEY"), "a key that nobody sealed");
    }
    let told = done(toolchain.rt().args(["tls", "status", "--storage"]).arg(&storage));
    let told = String::from_utf8(told.stdout).expect("a text");
    assert!(told.contains(DOMAIN) && told.contains("Pebble"), "{told}");

    let rate = renewed_under_load(port, &anchors, &issued);
    assert!(rate > RATE, "only {rate:.0} requests in a second");
    for server in [first, second] {
        assert_eq!(server.stop().code, Some(0));
    }
}
