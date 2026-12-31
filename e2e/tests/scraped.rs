//! Every metric of the contract in what a server answers, with the type that the contract gives. Those of Redis and of NATS
//! are in `services.rs`, which has their servers.

#![cfg(target_os = "linux")]

use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::Command;

use rt_e2e::figures::{missing, promised};
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::{Toolchain, done};

/// Writes a certificate for `localhost` and its key in `folder`.
fn certify(folder: &Path) {
    let mut command = Command::new("openssl");
    command.args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "30"]);
    command.args(["-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost"]);
    done(command.args(["-keyout", "key.pem", "-out", "cert.pem"]).current_dir(folder));
}

/// What the server on `port` answers to curl, which believes the certificate of `folder`.
fn asked(folder: &Path, port: u16, path: &str) -> String {
    let mut command = Command::new("curl");
    command.args(["--silent", "--show-error", "--fail", "--max-time", "30", "--cacert", "cert.pem"]);
    let output = done(command.arg(format!("https://localhost:{port}{path}")).current_dir(folder));
    String::from_utf8(output.stdout).expect("a text")
}

/// The value of the only series whose name and labels begin with `start`.
fn value(text: &str, start: &str) -> f64 {
    let found: Vec<&str> = text.lines().filter(|line| line.starts_with(start)).collect();
    let [line] = found[..] else { panic!("{start}: {found:?}\n{text}") };
    line.rsplit(' ').next().expect("a value").parse().expect("a number")
}

#[test]
fn a_server_has_every_metric_of_the_contract() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(place).program("scraped", &place.join("scraped"));
    let folder = program.parent().expect("a folder");
    certify(folder);
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
    let server = Server::run_on(Command::new(&program).current_dir(folder), &[("RT_CORES", "1")], address);
    let port = address.port();

    let function = asked(folder, port, "/");
    for _ in 0..3 {
        assert_eq!(asked(folder, port, &function), "3");
    }

    let text = asked(folder, port, "/_rt/metrics");
    let of_others = ["rt_redis_", "rt_nats_"];
    let mut promised = promised();
    promised.retain(|(name, _)| !of_others.iter().any(|other| name.starts_with(other)));
    assert!(promised.len() > 30, "{promised:?}");
    assert_eq!(missing(&text, &promised), [""; 0], "{text}");
    for (start, count) in [
        ("rt_fn_calls_total{", 3.0),
        ("rt_fn_duration_seconds_count{", 3.0),
        ("rt_sql_queries_total{", 1.0),
        ("rt_sql_query_duration_seconds_count{", 1.0),
        (r#"rt_cache_reads_total{result="miss"}"#, 1.0),
        (r#"rt_cache_reads_total{result="hit"}"#, 2.0),
        ("rt_log_dropped_total ", 0.0),
        ("rt_spans_dropped_total ", 0.0),
        ("rt_channel_dropped_total ", 0.0),
    ] {
        assert!((value(&text, start) - count).abs() < f64::EPSILON, "{start} is not {count}: {text}");
    }
    assert!(value(&text, r#"rt_tls_cert_expiry_seconds{domain="localhost"}"#) > 0.0, "{text}");
    assert_eq!(server.stop().code, Some(0));
}
