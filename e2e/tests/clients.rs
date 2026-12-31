//! The client of HTTP of a program: through a proxy, over HTTP/2 with a server of rt, to the places that its policy refuses,
//! and when it leaves before the end.

#![cfg(target_os = "linux")]

use std::fs;
use std::io;
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use rt_e2e::peer::{Peer, printed};
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::{Toolchain, done};

const PATIENCE: Duration = Duration::from_secs(10);
const HERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
const EVERYWHERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
const LOGIN: &str = "me:secret";
/// `LOGIN` as `Proxy-Authorization` has it.
const AUTHORIZATION: &str = "Basic bWU6c2VjcmV0";
const BLOCKED: &str = "ERR_DESTINATION_BLOCKED";

fn folder() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("clients")
}

fn toolchain() -> &'static Toolchain {
    static TOOLCHAIN: OnceLock<Toolchain> = OnceLock::new();
    TOOLCHAIN.get_or_init(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))))
}

fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| toolchain().program("clients", &folder()))
}

/// The name of this machine, whose address is of no public network and is not the one that a test allows.
fn own_name() -> String {
    let name = fs::read_to_string("/etc/hostname").expect("the name of the machine").trim().to_owned();
    let addresses: Vec<SocketAddr> = (name.as_str(), 80).to_socket_addrs().expect("its address").collect();
    let is_other = |address: &SocketAddr| address.ip() != Ipv4Addr::LOCALHOST;
    assert!(!addresses.is_empty() && addresses.iter().all(is_other), "{name}: {addresses:?}");
    name
}

/// Takes the bytes of each side to the other until both end.
fn join(client: &TcpStream, server: &TcpStream) {
    let carry = |mut from: &TcpStream, mut to: &TcpStream| {
        // A side that leaves in the middle ends the other one too.
        let _ = io::copy(&mut from, &mut to);
        let _ = to.shutdown(Shutdown::Write);
    };
    thread::scope(|scope| {
        scope.spawn(|| carry(client, server));
        carry(server, client);
    });
}

/// A proxy that asks for a password. Its tunnels go to `server`, whatever name they ask for, and any other request gets its
/// own first line.
fn proxy(server: SocketAddr) -> (Peer, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let lines = Arc::clone(&seen);
    let peer = Peer::start(HERE, move |mut asked| {
        lines.lock().expect("no thread failed").push(asked.line.clone());
        if asked.field("proxy-authorization") != Some(AUTHORIZATION) {
            return asked.reply("407 Proxy Authentication Required", "Proxy-Authenticate: Basic\r\n", "");
        }
        if asked.line.starts_with("CONNECT ") {
            let server = TcpStream::connect(server).expect("the server takes the connection");
            io::Write::write_all(&mut asked.stream, b"HTTP/1.1 200 Connected\r\n\r\n").expect("the client reads");
            asked.stream.set_read_timeout(None).expect("no limit");
            return join(&asked.stream, &server);
        }
        let line = asked.line.clone();
        asked.reply("200 OK", "", &line);
    });
    (peer, seen)
}

/// A server that gives back the first line of each request.
fn echo(address: SocketAddr) -> Peer {
    Peer::start(address, |asked| {
        let line = asked.line.clone();
        asked.reply("200 OK", "", &line);
    })
}

#[test]
fn a_proxy_gets_the_requests_that_are_not_for_this_machine_or_for_a_name_without_proxy() {
    let (peer, seen) = proxy(HERE);
    let own = echo(EVERYWHERE);
    let name = own_name();
    let url = format!("http://{LOGIN}@{}", peer.address);
    let given = printed(
        program(),
        &[
            ("PART", "proxies"),
            ("PROXY", &url),
            ("HTTP_PROXY", &url),
            ("NO_PROXY", &name),
            ("OWN", &format!("http://{name}:{}", own.address.port())),
        ],
    );
    let expected = "named: 200 GET http://a.test/a?b=c HTTP/1.1
an address: ERR_DESTINATION_BLOCKED
environment: 200 GET http://a.test/env HTTP/1.1
fetch: 200 GET http://a.test/fetch HTTP/1.1
not through it: 200 GET /direct HTTP/1.1
none: 200 GET /none HTTP/1.1
";
    assert_eq!(given, expected);
    assert_eq!(seen.lock().expect("no thread failed").len(), 3);
}

/// Starts the server that speaks TLS with a certificate for `secure.test`, and gives the certificate too.
fn secured() -> (Server, String) {
    let program = toolchain().program_set("secured", &folder(), "http_port = 0\n");
    let place = program.parent().expect("a folder");
    let mut command = Command::new("openssl");
    command.args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "30"]);
    command.args(["-subj", "/CN=secure.test", "-addext", "subjectAltName=DNS:secure.test"]);
    done(command.args(["-keyout", "key.pem", "-out", "cert.pem"]).current_dir(place));
    let pem = fs::read_to_string(place.join("cert.pem")).expect("the certificate");
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
    (Server::run_on(Command::new(&program).current_dir(place), &[("RT_CORES", "2")], address), pem)
}

#[test]
fn a_tunnel_of_a_proxy_has_tls_and_http2_up_to_the_server() {
    let (server, pem) = secured();
    let (peer, seen) = proxy(server.address);
    let url = format!("http://{LOGIN}@{}", peer.address);
    let stranger = format!("http://{}", peer.address);
    let given = printed(program(), &[("PART", "tunnels"), ("PROXY", &url), ("STRANGER", &stranger), ("CA", &pem)]);
    let answers: Vec<String> = (0..5).map(|at| format!("200 GET https://secure.test/{at}\n")).collect();
    let answers = answers.concat();
    let part = |name: &str, connections: &str| {
        format!("{name}: 200 GET https://secure.test/first\n{answers}{name}: 6 requests, {connections}\n")
    };
    let rest = "posted: 200 true
unknown authority: ERR_TLS_CERT
another name: ERR_TLS_CERT
no password: ERR_HTTP_PROXY
";
    let expected = [part("http2", "one connection"), part("http1", "several connections"), rest.to_owned()].concat();
    assert_eq!(given, expected);
    let seen = seen.lock().expect("no thread failed");
    let is_tunnel = |line: &String| {
        ["CONNECT secure.test:443 HTTP/1.1", "CONNECT other.test:443 HTTP/1.1"].contains(&line.as_str())
    };
    assert!(seen.iter().all(is_tunnel), "{seen:?}");
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn nothing_reaches_a_private_address_by_its_name_or_by_a_redirect() {
    let open = Peer::start(HERE, |asked| {
        let path = asked.path().to_owned();
        match path.strip_prefix("/to/").and_then(|rest| rest.split_once('?')) {
            Some((status, url)) => asked.reply(&format!("{status} Moved"), &format!("Location: {url}\r\n"), ""),
            None => asked.reply("200 OK", "", "here"),
        }
    });
    let hidden = echo(EVERYWHERE);
    let given = printed(
        program(),
        &[
            ("PART", "policies"),
            ("OPEN", &format!("http://{}", open.address)),
            ("HIDDEN", &hidden.address.port().to_string()),
            ("NAME", &own_name()),
        ],
    );
    let closed = format!("closed: {BLOCKED}\nfetch: {BLOCKED}\n").repeat(3);
    let redirects: String = [301, 302, 303, 307, 308].map(|status| format!("redirect {status}: {BLOCKED}\n")).concat();
    let some = format!("direct: {BLOCKED}\n{redirects}").repeat(2);
    let control = "control: 200 GET /control HTTP/1.1\n";
    assert_eq!(given, format!("{closed}allowed: 200 here\n{some}denied: {BLOCKED}\n{control}"));
    assert_eq!(hidden.connections(), 1, "only the control connects");
}

#[test]
fn a_program_that_leaves_a_request_ends_its_connection() {
    let (says, ended) = channel();
    let ended = Mutex::new(ended);
    let server = Peer::start(HERE, move |mut asked| match asked.path() {
        "/ended" => {
            let ended = ended.lock().expect("no thread failed");
            let count = (0..2).filter(|_| ended.recv_timeout(PATIENCE).is_ok()).count();
            asked.reply("200 OK", "", &format!("{count} ended"));
        }
        path => {
            if path == "/half" {
                let half = b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhalf";
                io::Write::write_all(&mut asked.stream, half).expect("the client reads");
            }
            asked.wait_for_end();
            says.send(()).expect("the test goes on");
        }
    });
    let given = printed(program(), &[("PART", "leaves"), ("SERVER", &format!("http://{}", server.address))]);
    assert_eq!(given, "no answer: ECANCELED\nhalf: 200 half\nhalf: true\nthen: 200 2 ended 0\n");
}
