//! `rt lsp` as an editor starts it (064 FR-001).

use std::io::Write as _;
use std::process::{Command, Stdio};

fn session(arguments: &[&str], messages: &[&str]) -> (Option<i32>, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rt"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("rt starts");
    let mut input = child.stdin.take().expect("an input");
    for message in messages {
        write!(input, "Content-Length: {}\r\n\r\n{message}", message.len()).expect("the message");
    }
    drop(input);
    let ran = child.wait_with_output().expect("rt ends");
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("UTF-8");
    (ran.status.code(), text(ran.stdout), text(ran.stderr))
}

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
const SHUTDOWN: &str = r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#;
const EXIT: &str = r#"{"jsonrpc":"2.0","method":"exit"}"#;

#[test]
fn a_session_answers_and_ends_with_the_code_of_the_protocol() {
    for arguments in [&["lsp"][..], &["lsp", "--stdio"]] {
        let (code, out, err) = session(arguments, &[INITIALIZE, SHUTDOWN, EXIT]);
        assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
        assert!(out.starts_with("Content-Length: ") && out.contains("\"renameProvider\""), "{out}");
    }
    assert_eq!(session(&["lsp"], &[INITIALIZE]).0, Some(1), "the editor went away without `shutdown`");
}
