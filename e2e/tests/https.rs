//! A server that speaks TLS by itself with the certificate of two files (032 FR-004), against curl and OpenSSL.

#![cfg(target_os = "linux")]

use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::secured::Secured;
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::{Toolchain, done};
use rt_x509::Certificate;

/// The files are looked at every minute.
const PATIENCE: Duration = Duration::from_secs(90);
const STEP: Duration = Duration::from_millis(500);
/// More than the windows of HTTP/2 and than many records of TLS.
const LARGE: usize = 5_000_003;

/// Writes a new certificate for `localhost` and its key in `folder`.
fn certify(folder: &Path) -> Vec<Certificate> {
    let mut command = Command::new("openssl");
    command.args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "30"]);
    command.args(["-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost"]);
    done(command.args(["-keyout", "key.pem", "-out", "cert.pem"]).current_dir(folder));
    let pem = fs::read_to_string(folder.join("cert.pem")).expect("the certificate");
    Certificate::from_pem_all(&pem).expect("a certificate")
}

/// What curl writes with `arguments`, in `folder`.
fn curl(folder: &Path, arguments: &[&str]) -> Vec<u8> {
    let mut command = Command::new("curl");
    command.args(["--silent", "--show-error", "--fail", "--max-time", "30", "--cacert", "cert.pem"]);
    done(command.args(arguments).current_dir(folder)).stdout
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("a text")
}

/// The program in its own folder, with a certificate and the port of plain HTTP `plain`.
fn program(name: &str, plain: u16) -> PathBuf {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let toolchain = Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR")));
    toolchain.program_set("secured", &place, &format!("http_port = {plain}\n"))
}

fn started(program: &Path, folder: &Path) -> Server {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
    Server::run_on(Command::new(program).current_dir(folder), &[("RT_CORES", "2")], address)
}

// covers 032/FR-004, 032/SC-002
#[test]
fn curl_reads_and_writes_with_each_protocol_and_follows_the_way_to_https() {
    let plain = free_port();
    let program = program("https", plain);
    let folder = program.parent().expect("a folder");
    certify(folder);
    let server = started(&program, folder);
    let port = server.address.port();
    let large: Vec<u8> = (0..LARGE).map(|at| u8::try_from(at % 251).expect("a byte")).collect();
    fs::write(folder.join("large"), &large).expect("a file");

    let url = format!("https://localhost:{port}/a?b=c");
    for (options, version) in
        [(&["--http2"][..], "2"), (&["--http1.1"], "1.1"), (&["--http2", "--tls-max", "1.2"], "2")]
    {
        let get = [options, &["--write-out", " %{http_version}", &url]].concat();
        assert_eq!(text(curl(folder, &get)), format!("GET {url} {version}"), "{options:?}");
        let sent = [options, &["--data-binary", "@large", &url]].concat();
        assert!(curl(folder, &sent) == large, "{options:?}: the body is another");
    }

    let moved = format!("http://localhost:{plain}/a?b=c");
    let answer = curl(folder, &["--write-out", " %{http_code} %{redirect_url}", &moved]);
    assert_eq!(text(answer), format!(" 308 {url}"));
    let followed = curl(folder, &["--location", "--dump-header", "headers", "--data", "again", &moved]);
    assert_eq!(text(followed), "again");
    let headers = fs::read_to_string(folder.join("headers")).expect("the headers");
    assert!(headers.contains(&format!("x-url: {url}")), "{headers}");
    assert_eq!(server.stop().code, Some(0));
}

/// The command of `h2spec`, which exists for x86-64 alone: another machine runs it through QEMU, with the C library of the
/// cross compiler.
fn h2spec() -> Command {
    const PROGRAM: &str = "/usr/local/bin/h2spec";
    if cfg!(target_arch = "x86_64") {
        return Command::new(PROGRAM);
    }
    let mut command = Command::new("qemu-x86_64-static");
    command.args(["-L", "/usr/x86_64-linux-gnu", PROGRAM]);
    command
}

// covers 033/FR-004, 033/SC-001
#[test]
fn http2_passes_every_case_of_h2spec() {
    let program = program("https-h2spec", 0);
    let folder = program.parent().expect("a folder");
    certify(folder);
    let server = started(&program, folder);
    let port = server.address.port().to_string();
    let mut command = h2spec();
    command.args(["--host", "localhost", "--port", &port, "--tls", "--insecure", "--strict"]);
    let output = command.output().expect("h2spec runs");
    let told = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success() && told.contains(" 0 skipped, 0 failed"), "{told}");
}

// covers 032/FR-004
#[test]
fn a_certificate_that_changes_leaves_the_open_connections() {
    let program = program("https-reload", 0);
    let folder = program.parent().expect("a folder");
    let first = certify(folder);
    let server = started(&program, folder);
    let address = server.address.to_string();
    let mut open = Client::over(Secured::connect(&address, "localhost", &first).expect("a connection"));
    assert_eq!(open.get("/").status, 200);

    let second = certify(folder);
    let start = Instant::now();
    while let Err(error) = Secured::connect(&address, "localhost", &second) {
        assert!(start.elapsed() < PATIENCE, "the server has the certificate before: {error}");
        assert_eq!(open.get("/").status, 200);
        thread::sleep(STEP);
    }
    assert_eq!(open.get("/").status, 200);
    drop(open);
    assert_eq!(server.stop().code, Some(0));
}
