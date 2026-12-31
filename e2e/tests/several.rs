//! The servers that the code of a program starts.

#![cfg(target_os = "linux")]

use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::{Answer, Client};
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::{Toolchain, done};

/// Enough connections for the two cores to have some.
const CONNECTIONS: usize = 32;
/// Enough for the server to read what was sent.
const MOMENT: Duration = Duration::from_millis(150);
/// Less than `shutdown.drain` of the program.
const SOON: Duration = Duration::from_secs(3);

fn started(cores: &str) -> Server {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    let program = PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        Toolchain::install(folder).program("several", &folder.join("several"))
    });
    Server::start(program, &[("RT_CORES", cores)])
}

/// Where the server at the port of the system is, as a request to the other one says.
fn inside(server: &Server) -> SocketAddr {
    let port = Client::connect(server.address).get("/port").body;
    SocketAddr::from((Ipv4Addr::LOCALHOST, port.parse().unwrap_or_else(|_| panic!("no port: {port}"))))
}

fn sent(client: &mut Client, path: &str) {
    client.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes());
}

fn posted(address: SocketAddr, length: usize) -> Answer {
    let mut client = Client::connect(address);
    let body = "x".repeat(length);
    client
        .send(format!("POST /length HTTP/1.1\r\nhost: localhost\r\ncontent-length: {length}\r\n\r\n{body}").as_bytes());
    client.answer()
}

#[test]
fn the_cores_have_the_two_servers_at_the_same_ports() {
    let server = started("2");
    let place = inside(&server);
    assert_ne!(place.port(), 0);
    for _ in 0..CONNECTIONS {
        assert_eq!(inside(&server), place, "each core gives the same port");
        assert_eq!(Client::connect(place).get("/").body, "inside");
        assert_eq!(Client::connect(server.address).get("/").body, "outside");
    }
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
}

#[test]
fn each_server_has_its_limits_and_its_address() {
    let server = started("1");
    let place = inside(&server);
    assert_eq!(posted(place, 16).body, "16");
    assert_eq!(posted(place, 17).status, 413);
    assert_eq!(posted(server.address, 17).body, "17");
    assert_eq!(Client::connect(server.address).get("/taken").body, "EADDRINUSE");
}

#[test]
fn a_server_that_stops_ends_its_request_and_the_other_goes_on() {
    let server = started("1");
    let place = inside(&server);
    let mut slow = Client::connect(place);
    sent(&mut slow, "/slow");
    thread::sleep(MOMENT);
    let mut stops = Client::connect(server.address);
    sent(&mut stops, "/stop");
    thread::sleep(MOMENT);
    assert!(TcpStream::connect(place).is_err(), "it takes no more connections");
    let answer = slow.answer();
    assert_eq!((answer.status, answer.body.as_str()), (200, "slow"));
    assert!(slow.is_closed());
    assert_eq!(stops.answer().body, "stopped");
    assert_eq!(Client::connect(server.address).get("/").body, "outside");
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
}

#[test]
fn a_request_that_does_not_end_in_the_time_of_the_stop_is_cut() {
    let server = started("1");
    let mut never = Client::connect(inside(&server));
    sent(&mut never, "/never");
    thread::sleep(MOMENT);
    let start = Instant::now();
    assert_eq!(Client::connect(server.address).get("/cut").body, "cut");
    assert!(never.is_closed());
    assert!(start.elapsed() < SOON, "{:?}", start.elapsed());
}

#[test]
fn the_process_ends_when_its_servers_have_stopped() {
    let server = started("1");
    assert_eq!(Client::connect(server.address).get("/end").body, "the last one");
    let ended = server.ended();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
}

/// What curl writes with `arguments`, in `folder`.
fn curl(folder: &Path, arguments: &[&str]) -> String {
    let mut command = Command::new("curl");
    command.args(["--silent", "--show-error", "--fail", "--max-time", "30", "--cacert", "cert.pem"]);
    command.args(["--write-out", " %{http_version}"]);
    String::from_utf8(done(command.args(arguments).current_dir(folder)).stdout).expect("a text")
}

#[test]
fn the_servers_beside_an_application_have_their_certificate_and_protocols() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(place).program("beside", &place.join("beside"));
    let folder = program.parent().expect("a folder");
    let mut command = Command::new("openssl");
    command.args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "30"]);
    command.args(["-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost"]);
    done(command.args(["-keyout", "key.pem", "-out", "cert.pem"]).current_dir(folder));
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
    let server = Server::run_on(Command::new(&program).current_dir(folder), &[("RT_CORES", "2")], address);

    let ports = Client::connect(server.address).get("/").body;
    let [both, old, plain] = ports.split(' ').collect::<Vec<_>>()[..] else { panic!("three ports: {ports}") };
    let secure = |port: &str| format!("https://localhost:{port}/");
    assert_eq!(curl(folder, &["--http2", &secure(both)]), "both https: 127.0.0.1 2");
    assert_eq!(curl(folder, &["--http1.1", &secure(both)]), "both https: 127.0.0.1 1.1");
    assert_eq!(curl(folder, &["--http2", &secure(old)]), "old https: 127.0.0.1 1.1");
    let open = format!("http://localhost:{plain}/");
    let forwarded = ["--header", "x-forwarded-for: 10.1.2.3"];
    let known = [&["--http2-prior-knowledge"][..], &forwarded, &[&open]].concat();
    assert_eq!(curl(folder, &known), "plain http: 10.1.2.3 2");
    assert_eq!(curl(folder, &[&open]), "plain http: 127.0.0.1 1.1");
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
}
