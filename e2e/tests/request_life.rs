//! A request after its answer, without its client and out of time, asked from outside (033 FR-001, FR-009).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

/// More than the time that `requestTimeout` gives and than the work of `/work`.
const WAIT: Duration = Duration::from_millis(600);

// covers 033/FR-001, 033/FR-009
#[test]
fn a_request_works_after_its_answer_and_knows_when_nobody_waits() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("request-life", &folder.join("request-life"));
    // One core, so that every request finds the notes of the others.
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);

    assert_eq!(client.get("/work").body, "before the work");
    assert_eq!(client.get("/notes").body, "", "the answer does not wait for the work");
    sleep(WAIT);
    assert_eq!(client.get("/notes").body, "worked", "nobody aborts the signal of a request that ends well");

    assert_eq!(client.get("/long-work").body, "before the work");
    sleep(WAIT);
    assert_eq!(client.get("/notes").body, "long work: TimeoutError");

    let begin = Instant::now();
    assert_eq!(client.get("/late").status, 504);
    assert!((WAIT / 4..WAIT * 2).contains(&begin.elapsed()), "{:?}", begin.elapsed());
    assert_eq!(client.get("/notes").body, "late: TimeoutError");

    let mut other = Client::connect(server.address);
    other.send(b"GET /left HTTP/1.1\r\nhost: localhost\r\n\r\n");
    sleep(WAIT / 4);
    drop(other);
    sleep(WAIT / 4);
    assert_eq!(client.get("/notes").body, "left: AbortError");

    assert_eq!(client.get("/failed-work").body, "before the failure");
    sleep(WAIT);
    assert_eq!(client.get("/notes").status, 200, "the server goes on");
    let ended = server.stop();
    assert_eq!(ended.code, Some(0));
    assert!(ended.errors.contains("the work failed"), "{}", ended.errors);
}
