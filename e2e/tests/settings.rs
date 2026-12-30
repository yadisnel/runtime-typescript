//! What `rt.toml` sets for the program when it runs (012 `contracts/program-object.md`, D-035).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const CONNECTIONS: usize = 64;
/// `limits.request_timeout` of the program.
const REQUEST_TIMEOUT: Duration = Duration::from_millis(500);

fn post(client: &mut Client, body: &str) -> u16 {
    let head = format!("POST / HTTP/1.1\r\nhost: localhost\r\ncontent-length: {}\r\n\r\n", body.len());
    client.send((head + body).as_bytes());
    client.answer().status
}

// covers 033/FR-003, 033/FR-013, 033/FR-015, 002/FR-008, 056/FR-009
#[test]
fn the_program_runs_with_what_its_project_sets() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program_with("settings", &folder.join("settings"), &[]);
    let server = Server::start(&program, &[]);

    // Each core counts its own requests, so as many cores answered as answers say 1.
    let firsts = (0..CONNECTIONS)
        .map(|_| Client::connect(server.address).get("/").body)
        .filter(|body| body.starts_with(r#"{"requests":1,"#))
        .count();
    assert!((1..=2).contains(&firsts), "{firsts} cores answered");

    assert_eq!(post(&mut Client::connect(server.address), &"x".repeat(1 << 10)), 200);
    assert_eq!(post(&mut Client::connect(server.address), &"x".repeat((1 << 10) + 1)), 413);

    let mut client = Client::connect(server.address);
    let begin = Instant::now();
    assert_eq!(client.get("/never").status, 504);
    assert!(begin.elapsed() >= REQUEST_TIMEOUT / 2, "{:?}", begin.elapsed());
    assert_eq!(client.get("/").status, 200, "the connection goes on");

    for (path, location) in
        [("/old/a/b?x=1", "/new/a/b?x=1"), ("/other/", "/other"), ("//evil.example/", "/evil.example")]
    {
        let answer = client.get(path);
        assert_eq!((answer.status, answer.header("location")), (308, Some(location)), "{path}");
    }
    assert_eq!(client.get("/shown/one?x=1").body, "?name=one&x=1", "a rewrite");
    assert_eq!(client.get("/search").body, "ERR_REGEX_STEPS");
}
