//! TLS between a program and OpenSSL, on both sides: each version with each cipher suite and each kind of key, the choice of
//! the protocol, the certificates of the clients, and what neither side accepts.

#![cfg(target_os = "linux")]

use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::peer::printed;
use rt_e2e::server::free_port;
use rt_e2e::toolchain::{Toolchain, done};

const PATIENCE: Duration = Duration::from_secs(20);
const STEP: Duration = Duration::from_millis(20);
/// The seconds that a client of OpenSSL may take.
const LIMIT: &str = "20";
/// The kinds of keys of the certificates, each with its options for `openssl req`.
const KEYS: [(&str, &[&str]); 4] = [
    ("p256", &["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256"]),
    ("p384", &["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-384"]),
    ("ed25519", &["-newkey", "ed25519"]),
    ("rsa", &["-newkey", "rsa:2048"]),
];
const SUITES_13: [&str; 3] = ["TLS_AES_128_GCM_SHA256", "TLS_AES_256_GCM_SHA384", "TLS_CHACHA20_POLY1305_SHA256"];
const CIPHERS_12: [&str; 3] = ["AES128-GCM-SHA256", "AES256-GCM-SHA384", "CHACHA20-POLY1305"];

/// The folder with the certificates, all of them signed by `ca.pem` but `other.pem`, which signs itself.
fn certificates() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("openssl-certificates");
        fs::create_dir_all(&folder).expect("a folder");
        let [(_, p256), ..] = KEYS;
        certify(&folder, "ca", &[p256, &["-addext", "basicConstraints=critical,CA:TRUE"]].concat());
        certify(&folder, "other", p256);
        let signed = ["-CA", "ca.pem", "-CAkey", "ca.key"];
        for (name, key) in KEYS {
            certify(&folder, name, &[key, &signed, &["-addext", "subjectAltName=DNS:rt.test"]].concat());
        }
        certify(&folder, "client", &[p256, &signed].concat());
        folder
    })
}

/// Makes `<name>.pem`, for the subject `name`, and `<name>.key`.
fn certify(folder: &Path, name: &str, options: &[&str]) {
    let mut command = Command::new("openssl");
    command.args(["req", "-x509", "-config", "/dev/null", "-nodes", "-days", "30", "-subj", &format!("/CN={name}")]);
    command.args(options).args(["-keyout", &format!("{name}.key"), "-out", &format!("{name}.pem")]);
    done(command.current_dir(folder));
}

fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        Toolchain::install(folder).program("tls-peers", &folder.join("tls-peers"))
    })
}

/// The text of a file of [`certificates`].
fn pem(name: &str) -> String {
    fs::read_to_string(certificates().join(name)).expect("a certificate or a key")
}

/// Each version and each of its cipher suites for a certificate with a key of the kind `key`, as the options of OpenSSL.
fn suites(key: &str) -> Vec<(&'static str, Vec<String>)> {
    let signs = if key == "rsa" { "RSA" } else { "ECDSA" };
    let new = SUITES_13.map(|suite| ("TLSv1.3", ["-tls1_3", "-ciphersuites", suite].map(str::to_owned).to_vec()));
    let old = CIPHERS_12.map(|cipher| {
        let options = vec!["-tls1_2".to_owned(), "-cipher".to_owned(), format!("ECDHE-{signs}-{cipher}")];
        ("TLSv1.2", options)
    });
    new.into_iter().chain(old).collect()
}

/// A process that ends with its test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The program as a server, which writes its port and then a line for each connection.
struct Program {
    lines: BufReader<ChildStdout>,
    port: String,
    _process: Running,
}

impl Program {
    fn start(key: &str, variables: &[(&str, &str)]) -> Self {
        let mut command = Command::new(program());
        command.env_clear().envs([("PART", "server"), ("RT_CORES", "1")]).envs(variables.iter().copied());
        command.env("CERT", pem(&format!("{key}.pem"))).env("KEY", pem(&format!("{key}.key")));
        let mut process = command.stdout(Stdio::piped()).spawn().expect("the program");
        let lines = BufReader::new(process.stdout.take().expect("its output"));
        let mut started = Self { lines, port: String::new(), _process: Running(process) };
        started.port = started.line();
        started
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        self.lines.read_line(&mut line).expect("a line of the program");
        line.trim_end().to_owned()
    }

    /// What a client of OpenSSL with `options` reads after it writes a line, and what the program says of it.
    fn asked(&mut self, options: &[&str]) -> (String, String) {
        let mut command = Command::new("/usr/bin/timeout");
        command.args([LIMIT, "openssl", "s_client", "-quiet", "-connect", &format!("127.0.0.1:{}", self.port)]);
        command.args(["-servername", "rt.test", "-verify_hostname", "rt.test", "-CAfile", "ca.pem"]);
        command.arg("-verify_return_error").args(options).current_dir(certificates());
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut client = command.spawn().expect("OpenSSL");
        // A client whose handshake fails may end before it reads.
        let _ = client.stdin.take().expect("its input").write_all(b"hello\n");
        let output = client.wait_with_output().expect("the end of the client");
        (String::from_utf8_lossy(&output.stdout).into_owned(), self.line())
    }
}

/// A server of OpenSSL that gives back each line from its end to its start, and its port.
fn openssl(key: &str, options: &[&str]) -> (Running, String) {
    let port = free_port();
    let mut command = Command::new("openssl");
    command.args(["s_server", "-rev", "-accept", &format!("127.0.0.1:{port}"), "-CAfile", "ca.pem"]);
    command.args(["-cert", &format!("{key}.pem"), "-key", &format!("{key}.key")]).args(options);
    command.current_dir(certificates()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let running = Running(command.spawn().expect("OpenSSL"));
    let start = Instant::now();
    while TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err() {
        assert!(start.elapsed() < PATIENCE, "OpenSSL does not listen");
        thread::sleep(STEP);
    }
    (running, port.to_string())
}

/// What the program prints as a client of the server at `port`.
fn client(port: &str, variables: &[(&str, &str)]) -> String {
    let ca = pem("ca.pem");
    let own = [("PART", "client"), ("PORT", port), ("CA", ca.as_str())];
    printed(program(), &[&own, variables].concat())
}

#[test]
fn a_client_of_openssl_speaks_with_each_suite_and_each_key() {
    for (key, _) in KEYS {
        let mut server = Program::start(key, &[]);
        for (version, options) in suites(key) {
            let options: Vec<&str> = options.iter().map(String::as_str).chain(["-alpn", "h2"]).collect();
            let seen = server.asked(&options);
            assert_eq!(seen, ("HELLO\n".to_owned(), format!("{version} h2 nobody")), "{key} {options:?}");
        }
    }
}

#[test]
fn a_server_of_openssl_speaks_with_each_suite_and_each_key() {
    for (key, _) in KEYS {
        for (version, options) in suites(key) {
            let options: Vec<&str> = options.iter().map(String::as_str).chain(["-alpn", "http/1.1"]).collect();
            let (_server, port) = openssl(key, &options);
            assert_eq!(client(&port, &[]), format!("{version} http/1.1 CN={key} olleh\n"), "{options:?}");
        }
    }
}

#[test]
fn without_a_choice_of_protocol_there_is_none() {
    let mut server = Program::start("p256", &[]);
    assert_eq!(server.asked(&["-tls1_3"]).1, "TLSv1.3 null nobody");
    let (_server, port) = openssl("p256", &["-tls1_3"]);
    assert_eq!(client(&port, &[]), "TLSv1.3 null CN=p256 olleh\n");
}

#[test]
fn a_program_checks_the_certificates_of_the_clients() {
    let ca = pem("ca.pem");
    let mut server = Program::start("p256", &[("CLIENT_CA", &ca)]);
    for (version, option) in [("TLSv1.3", "-tls1_3"), ("TLSv1.2", "-tls1_2")] {
        let seen = server.asked(&[option, "-cert", "client.pem", "-key", "client.key"]);
        assert_eq!(seen, ("HELLO\n".to_owned(), format!("{version} null CN=client")));
        let strange = server.asked(&[option, "-cert", "other.pem", "-key", "other.key"]);
        assert_eq!(strange, (String::new(), "ERR_TLS_CERT".to_owned()), "{option}");
        assert_eq!(server.asked(&[option]), (String::new(), "ERR_TLS_HANDSHAKE".to_owned()), "{option} without any");
    }
}

#[test]
fn a_program_gives_its_certificate_to_a_server_that_asks_for_it() {
    let (own, key) = (pem("client.pem"), pem("client.key"));
    for (version, option) in [("TLSv1.3", "-tls1_3"), ("TLSv1.2", "-tls1_2")] {
        let (_server, port) = openssl("p256", &[option, "-Verify", "1", "-verify_return_error"]);
        assert_eq!(client(&port, &[("CERT", &own), ("KEY", &key)]), format!("{version} null CN=p256 olleh\n"));
        assert_eq!(client(&port, &[]), "ERR_TLS_HANDSHAKE\n", "{option} without any");
    }
}

#[test]
fn tls_starts_on_a_connection_that_is_open() {
    for (version, option) in [("TLSv1.3", "-tls1_3"), ("TLSv1.2", "-tls1_2")] {
        let (_server, port) = openssl("p256", &[option, "-alpn", "h2"]);
        assert_eq!(client(&port, &[("UPGRADE", "1")]), format!("{version} h2 CN=p256 olleh\n"));
    }
    let (_strange, port) = openssl("other", &["-tls1_3"]);
    assert_eq!(client(&port, &[("UPGRADE", "1")]), "ERR_TLS_CERT\n", "nobody that the client knows signs it");
}

#[test]
fn a_server_changes_its_certificate_without_stopping() {
    let (cert, key) = (pem("p384.pem"), pem("p384.key"));
    let mut server = Program::start("other", &[("NEXT_CERT", &cert), ("NEXT_KEY", &key)]);
    assert_eq!(server.asked(&["-tls1_3"]).0, "", "nobody that the client knows signs it");
    for (version, option) in [("TLSv1.3", "-tls1_3"), ("TLSv1.2", "-tls1_2")] {
        assert_eq!(server.asked(&[option]), ("HELLO\n".to_owned(), format!("{version} null nobody")));
    }
}

#[test]
fn what_a_side_does_not_accept_ends_the_handshake() {
    let mut server = Program::start("p256", &[("MIN_VERSION", "1.3")]);
    assert_eq!(server.asked(&["-tls1_2"]), (String::new(), "ERR_TLS_HANDSHAKE".to_owned()));
    let (_old, port) = openssl("p256", &["-tls1_2"]);
    assert_eq!(client(&port, &[("MIN_VERSION", "1.3")]), "ERR_TLS_HANDSHAKE\n");
    let (_strange, port) = openssl("other", &["-tls1_3"]);
    assert_eq!(client(&port, &[]), "ERR_TLS_CERT\n", "nobody that the client knows signs it");
    let (_nameless, port) = openssl("client", &["-tls1_3"]);
    assert_eq!(client(&port, &[]), "ERR_TLS_CERT\n", "it has no name");
}
