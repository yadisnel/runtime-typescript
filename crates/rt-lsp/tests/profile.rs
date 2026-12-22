//! The profile that builds `rt` lets the server survive a panic (D-079). A test always unwinds, whatever its profile
//! says, so what is run here is a program.

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

const REQUESTS: [&str; 5] = [
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
    r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{}}"#,
    r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{}}"#,
    r#"{"jsonrpc":"2.0","id":4,"method":"shutdown"}"#,
    r#"{"jsonrpc":"2.0","method":"exit"}"#,
];

/// A session of `examples/failing.rs`, built with `profile`. The options that do not change what a panic does make the
/// build short.
fn session(profile: &str) -> Output {
    let quick = ["lto=false", "opt-level=0", "codegen-units=16", "debug=false"];
    let quick = quick.map(|option| format!("profile.{profile}.{option}"));
    let mut child = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["run", "--quiet", "--offline", "--example", "failing", "--profile", profile])
        .args(quick.iter().flat_map(|option| ["--config", option]))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cargo starts");
    let mut input = child.stdin.take().expect("an input");
    let messages = REQUESTS.map(|text| format!("Content-Length: {}\r\n\r\n{text}", text.len()));
    input.write_all(messages.concat().as_bytes()).expect("the messages");
    drop(input);
    child.wait_with_output().expect("the session ends")
}

#[test]
fn a_request_that_panics_does_not_end_the_session_of_the_rt_that_ships() {
    let ran = session("toolchain");
    let out = String::from_utf8_lossy(&ran.stdout);
    assert_eq!(ran.status.code(), Some(0), "{out}\n{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(out.matches("the server failed; its log says why").count(), 2, "{out}");
    assert!(out.contains(r#""id":4"#), "{out}");
}
