//! What a program that `rt` built does with the errors that nothing catches (005).

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

use rt_e2e::client::Client;
use rt_e2e::server::{Server, free_port};
use rt_e2e::toolchain::Toolchain;

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))));

fn program(name: &str) -> std::path::PathBuf {
    TOOLCHAIN.program(name, &Path::new(env!("CARGO_TARGET_TMPDIR")).join("uncaught"))
}

// covers 005/FR-012, 005/FR-015
#[test]
fn an_error_of_a_request_is_a_500_and_a_line_of_the_log() {
    let server = Server::start(&program("uncaught"), &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    let answers = ["/throws?key=secret", "/", "/rejects", "/answers", "/"].map(|path| client.get(path).status);
    assert_eq!(answers, [500, 200, 500, 200, 200]);
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
    let first_lines: Vec<&str> = ended.errors.lines().filter(|line| line.starts_with("error: ")).collect();
    assert_eq!(
        first_lines,
        [
            "error: GET http://localhost/throws failed: TypeError: thrown by the handler",
            "error: GET http://localhost/rejects failed: RangeError: before the answer",
            "error: core 0: a promise was rejected and nothing handles it: RangeError: beside the answer",
        ],
        "{}",
        ended.errors
    );
}

// covers 033/FR-011
#[test]
fn an_http_error_is_the_answer() {
    let server = Server::start(&program("uncaught"), &[("RT_CORES", "1")]);
    let mut client = Client::connect(server.address);
    let refused = client.get("/refused");
    assert_eq!((refused.status, refused.header("retry-after")), (429, Some("5")));
    assert_eq!(
        refused.body,
        r#"{"type":"about:blank","title":"Too Many Requests","status":429,"detail":"Not so fast"}"#
    );
    let closed = client.get("/closed");
    assert_eq!(closed.status, 503);
    // `rt build` makes a development build, whose clients read the errors.
    assert!(closed.body.contains(r#""detail":"HttpError: The store is closed","stack":"    at "#), "{}", closed.body);
    client.send(b"GET /closed HTTP/1.1\r\nhost: localhost\r\naccept: text/html\r\n\r\n");
    let page = client.answer();
    assert_eq!(page.header("content-type"), Some("text/html; charset=utf-8"));
    assert!(page.body.contains("<h1>HttpError: The store is closed</h1>"), "{}", page.body);
    let errors = server.stop().errors;
    assert!(!errors.contains("Not so fast"), "{errors}");
    assert!(errors.contains("GET http://localhost/closed failed: HttpError: The store is closed\n"), "{errors}");
}

// covers 053/FR-009
#[test]
fn a_program_is_told_of_the_errors_that_nobody_catches() {
    let server = Server::start(&program("uncaught"), &[("RT_CORES", "1")]);
    // Each one stays open: a client that leaves would end its request.
    let mut clients = Vec::new();
    for path in ["/throws?key=secret", "/refused", "/closed", "/rejects", "/answers", "/later", "/cut"] {
        let mut client = Client::connect(server.address);
        client.send(format!("GET {path} HTTP/1.1\r\nhost: a\r\n\r\n").as_bytes());
        clients.push(client);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let ended = server.stop();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
    let told: Vec<&str> = ended.errors.lines().filter(|line| line.starts_with("told: ")).collect();
    assert_eq!(
        told,
        [
            "told: endpoint GET /throws 32 TypeError: thrown by the handler",
            "told: endpoint GET /closed 32 HttpError: The store is closed",
            "told: endpoint GET /rejects 32 RangeError: before the answer",
            "told: endpoint GET /answers 32 RangeError: beside the answer",
            "told: endpoint GET /later 32 RangeError: after the answer",
            "told: endpoint GET /cut 32 RangeError: inside the answer",
        ],
        "{}",
        ended.errors
    );
    assert_eq!(ended.errors.matches("the observer fails").count(), 1, "{}", ended.errors);
}

// covers 005/FR-014
#[test]
fn a_module_that_fails_at_the_start_ends_the_process() {
    let mut command = Command::new(program("failed-start"));
    let port = free_port().to_string();
    let output = command.env_clear().env("PORT", port).env("RT_CORES", "2").output().expect("it runs");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{errors}");
    assert!(errors.starts_with("rt: uncaught error: RangeError: 'many' is no limit\n    at limit ("), "{errors}");
    assert!(errors.contains("src/main.ts:6:"), "{errors}");
    assert_eq!(errors.matches("uncaught error").count(), 1, "each core fails, and one of them says it: {errors}");
}
