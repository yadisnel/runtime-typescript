//! `examples/hello` built with `rt build` and asked from outside (014).

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// The first size of a body that the server refuses: over 1 MiB (D-035).
const TOO_LARGE: usize = 1024 * 1024 + 1;

static HELLO: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).example("hello", &folder.join("m0-hello"))
});

fn hello() -> Server {
    Server::start(&HELLO, &[("RT_CORES", "2")])
}

// covers 014/FR-001, 014/FR-003, 014/FR-004, 014/FR-006, 014/SC-001
#[test]
fn the_example_answers_a_text_a_json_and_a_404() {
    let server = hello();
    let mut client = Client::connect(server.address);
    let answers = ["/", "/json", "/other"].map(|path| client.get(path));
    let shown = answers.each_ref().map(|a| (a.status, a.header("content-type").unwrap_or_default(), a.body.as_str()));
    let text = "text/plain;charset=UTF-8";
    let json = ("application/json", r#"{"message":"Hello, world!"}"#);
    assert_eq!(shown, [(200, text, "Hello, world!"), (200, json.0, json.1), (404, text, "Not found")]);
    assert_eq!(server.stop().code, Some(0));
}

// covers 014/FR-002
#[test]
fn requests_sent_together_are_answered_in_order() {
    let server = hello();
    let mut client = Client::connect(server.address);
    let request = |path: &str| format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n");
    client.send([request("/json"), request("/"), request("/none")].concat().as_bytes());
    let answers = [client.answer(), client.answer(), client.answer()];
    assert_eq!(answers.map(|a| a.status), [200, 200, 404]);
    assert_eq!(client.get("/").body, "Hello, world!");
}

// covers 014/FR-002
#[test]
fn a_body_over_the_limit_is_a_413() {
    let server = hello();
    let mut client = Client::connect(server.address);
    client.send(format!("POST / HTTP/1.1\r\nhost: localhost\r\ncontent-length: {TOO_LARGE}\r\n\r\n").as_bytes());
    assert_eq!(client.answer().status, 413);
    assert!(client.is_closed());
    assert_eq!(Client::connect(server.address).get("/").status, 200);
}

/// The bytes that all the cores took from their heaps after `count` requests of `path` on one connection.
fn heap_bytes(path: &str, count: usize) -> u64 {
    let server = Server::start(&HELLO, &[("RT_CORES", "1"), ("RT_GC_STATS", "1")]);
    let mut client = Client::connect(server.address);
    for _ in 0..count {
        assert_eq!(client.get(path).status, 200);
    }
    let ended = server.stop();
    let line = ended.errors.lines().find_map(|line| line.strip_prefix("rt-gc: "));
    let line = line.unwrap_or_else(|| panic!("no figures in {:?}", ended.errors));
    let value = line.split(' ').find_map(|part| part.strip_prefix("allocated_bytes="));
    value.and_then(|value| value.parse().ok()).unwrap_or_else(|| panic!("no bytes in {line:?}"))
}

// covers 014/FR-005, 014/SC-003
#[test]
fn a_request_takes_nothing_from_the_heap() {
    for path in ["/", "/json"] {
        assert_eq!(heap_bytes(path, 2_000), heap_bytes(path, 100), "{path}");
    }
}
