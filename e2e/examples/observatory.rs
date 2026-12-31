//! `examples/fullstack` with TLS, looked at with the HTTP Observatory of Mozilla: its grade is A+.
//! `scripts/observatory` runs the scanner in this machine.

#![cfg(target_os = "linux")]

use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::Command;

use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::{Toolchain, done, root};

/// Writes a certificate for 127.0.0.1 and its key in `folder`.
fn certify(folder: &Path) {
    let mut command = Command::new("openssl");
    command.args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "30"]);
    command.args(["-subj", "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1"]);
    done(command.args(["-keyout", "key.pem", "-out", "cert.pem"]).current_dir(folder));
}

/// Runs the check with `arguments` and gives what it writes, once it finds nothing wrong.
fn check(arguments: &[&str]) -> String {
    let output = done(Command::new("bash").arg(root().join("scripts/observatory/run.sh")).args(arguments));
    String::from_utf8(output.stdout).expect("a text")
}

#[test]
fn the_observatory_gives_the_application_its_best_grade() {
    // The check has to find what is wrong in a site before it says that this one is right.
    check(&["--test"]);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let copy = folder.join("observatory");
    // A run before this one left its database there.
    let _ = fs::remove_dir_all(&copy);
    let plain = free_port();
    let settings = format!("\n[tls]\nmode = \"files\"\ncert = \"cert.pem\"\nkey = \"key.pem\"\nhttp_port = {plain}\n");
    let program = Toolchain::install(folder).example_set("fullstack", &copy, &settings);
    // The migrations are in the folder where the program runs.
    let place = copy.join("fullstack");
    certify(&place);
    let database = place.join("observatory.db");
    let variables = [
        ("RT_SECRET", "a secret that only this test has"),
        ("DATABASE", database.to_str().expect("a path")),
        ("SMTP_HOST", "127.0.0.1"),
        ("SMTP_PORT", "1"),
    ];
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
    let server = Server::run_on(Command::new(&program).current_dir(&place), &variables, address);
    let certificate = place.join("cert.pem");
    let ports = [plain, address.port()].map(|port| port.to_string());
    let out = check(&[certificate.to_str().expect("a path"), &ports[0], &ports[1]]);
    assert!(out.starts_with("grade A+, "), "{out}");
    assert_eq!(server.stop().code, Some(0));
}
