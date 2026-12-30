//! `rt mcp` in `examples/fullstack`, as a coding agent uses it (064 SC-004): it checks a broken file, applies the fix
//! and runs the tests.

#![cfg(target_os = "linux")]

use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::Stdio;

use rt_e2e::toolchain::{Toolchain, copy_folder, root};

const BROKEN: &str = "src/server/people.ts";
/// What the agent has left at its end.
const WRONG: &str = "\nvar limit = 1;\nexport { limit };\n";
const BEGIN: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#;
const LIST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

fn call(tool: &str, arguments: &str) -> String {
    let params = format!(r#"{{"name":"{tool}","arguments":{arguments}}}"#);
    format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{params}}}"#)
}

// covers 064/FR-007, 064/SC-004
#[test]
fn an_agent_mends_a_file_and_runs_the_tests() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("agent-session");
    let _ = fs::remove_dir_all(&folder);
    let toolchain = Toolchain::install(&folder);
    let project = folder.join("fullstack");
    copy_folder(&root().join("examples/fullstack"), &project);
    let text = fs::read_to_string(project.join(BROKEN)).expect("the file");
    fs::write(project.join(BROKEN), format!("{text}{WRONG}")).expect("the broken file");
    let page = r#"{"method":"GET","path":"/sign-in"}"#;
    let messages = [
        BEGIN.to_owned(),
        LIST.to_owned(),
        call("rt_check", "{}"),
        call("rt_fix", "{}"),
        call("rt_check", "{}"),
        call("rt_test", r#"{"paths":["tests/pages.test.ts"]}"#),
        call("rt_run_route", page),
    ];
    let mut command = toolchain.rt();
    command.arg("mcp").current_dir(&project).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("rt starts");
    let mut input = child.stdin.take().expect("an input");
    input.write_all(format!("{}\n", messages.join("\n")).as_bytes()).expect("the messages");
    drop(input);
    let ran = child.wait_with_output().expect("rt ends");
    let errors = String::from_utf8_lossy(&ran.stderr);
    let out = String::from_utf8(ran.stdout).expect("UTF-8");
    let answers: Vec<&str> = out.lines().collect();
    let [_, tools, broken, fixed, right, tests, sign_in] = answers[..] else { panic!("{out}{errors}") };
    for tool in ["rt_check", "rt_fix", "rt_test", "rt_run_route"] {
        assert!(tools.contains(&format!(r#""name":"{tool}""#)), "{tools}");
    }
    assert!(broken.contains(r#""code":"strict::var""#) && broken.contains(BROKEN), "{broken}");
    assert!(fixed.contains(r#""applied":true"#), "{fixed}");
    assert!(right.contains(r#""structuredContent":{"diagnostics":[]}"#), "{right}");
    assert!(tests.contains(r#""failed":[]"#) && !tests.contains(r#""passed":0"#), "{tests}");
    assert!(sign_in.contains(r#""status":200"#), "{sign_in}");
    let mended = fs::read_to_string(project.join(BROKEN)).expect("the file");
    assert_eq!(mended, format!("{text}{}", WRONG.replace("var", "let")));
}
