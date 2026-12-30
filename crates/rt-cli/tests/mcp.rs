//! `rt mcp` as an agent starts it (064 FR-007).

mod support;

use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Stdio};

use rt_pkg_test::serve;
use support::{Project, Ran};

const TOOL: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"NAME","arguments":{}}}"#;

fn rt(project: &Project, arguments: &[&str]) -> Command {
    let own = project.0.join("toolchain/bin/rt");
    let mut command = Command::new(if own.is_file() { own } else { env!("CARGO_BIN_EXE_rt").into() });
    command.args(arguments).current_dir(&project.0).env("XDG_CACHE_HOME", project.0.join("user-cache"));
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// The answers to some messages, a line each, and the exit code.
fn session(project: &Project, arguments: &[&str], messages: &[String]) -> (Option<i32>, Vec<String>) {
    let mut child = rt(project, arguments).spawn().expect("rt starts");
    let mut input = child.stdin.take().expect("an input");
    input.write_all(format!("{}\n", messages.join("\n")).as_bytes()).expect("the messages");
    drop(input);
    let ran = child.wait_with_output().expect("rt ends");
    assert_eq!(String::from_utf8_lossy(&ran.stderr), "");
    let out = String::from_utf8(ran.stdout).expect("UTF-8");
    (ran.status.code(), out.lines().map(str::to_owned).collect())
}

#[test]
fn a_session_checks_fixes_and_builds_the_project() {
    let files = [("app/src/main.ts", "var a = 1;\nexport { a };\n"), ("app/rt.toml", support::MANIFEST)];
    let project = Project::new(&files);
    let begin = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#;
    let call = |name: &str| TOOL.replace("NAME", name);
    let messages = [begin.to_owned(), call("rt_check"), call("rt_build"), call("rt_fix"), call("rt_check")];
    let (code, out) = session(&project, &["-C", "app", "mcp"], &messages);
    assert_eq!((code, out.len()), (Some(0), 5), "{out:?}");
    assert!(out[0].contains(r#""protocolVersion":"2025-06-18""#), "{}", out[0]);
    assert!(out[1].contains(r#""code":"strict::var""#), "{}", out[1]);
    assert!(out[2].contains(r#""ok":false"#) && out[2].contains(r#""code":"strict::var""#), "{}", out[2]);
    assert!(out[3].contains(r#""applied":true"#), "{}", out[3]);
    assert!(out[4].contains(r#""structuredContent":{"diagnostics":[]}"#), "{}", out[4]);
    let main = fs::read_to_string(project.0.join("app/src/main.ts")).expect("the file");
    assert_eq!(main, "let a = 1;\nexport { a };\n");
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("the folder");
    for entry in fs::read_dir(from).expect("a folder") {
        let entry = entry.expect("an entry");
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy(&from, &to);
        } else {
            fs::copy(&from, &to).expect("a file");
        }
    }
}

/// The session of SC-004 up to the tests, which only run in Linux: `e2e/examples/agent_session.rs` has them.
#[test]
fn a_session_mends_a_file_of_the_whole_example() {
    let project = Project::new(&[("toolchain/bin/keep", "")]);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    symlink(root.join("std"), project.0.join("toolchain/std")).expect("the library");
    copy(&root.join("examples/fullstack"), &project.0.join("app"));
    let broken = project.0.join("app/src/server/people.ts");
    let text = fs::read_to_string(&broken).expect("the file");
    let wrong = "\nvar limit = 1;\nexport { limit };\n";
    fs::write(&broken, format!("{text}{wrong}")).expect("the broken file");
    let call = |name: &str| TOOL.replace("NAME", name);
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#.to_owned();
    let messages =
        [list, call("rt_check"), call("rt_fix"), call("rt_check"), call("rt_routes"), call("rt_server_functions")];
    let (code, out) = session(&project, &["-C", "app", "mcp"], &messages);
    assert_eq!((code, out.len()), (Some(0), 6), "{out:?}");
    assert!(out[0].contains(r#""name":"rt_fix""#), "{}", out[0]);
    assert!(out[1].contains(r#""code":"strict::var""#) && out[1].contains("src/server/people.ts"), "{}", out[1]);
    assert!(out[2].contains(r#""applied":true"#), "{}", out[2]);
    assert!(out[3].contains(r#""structuredContent":{"diagnostics":[]}"#), "{}", out[3]);
    assert!(out[4].contains(r#""pattern":"/tasks/:id""#), "{}", out[4]);
    let messages = r#""name":"messages","kind":"stream","file":"src/server/chat.server.ts","input":"{ after: i64; }""#;
    assert!(out[5].contains(messages), "{}", out[5]);
    let mended = fs::read_to_string(broken).expect("the file");
    assert_eq!(mended, format!("{text}{}", wrong.replace("var", "let")));
}

#[test]
fn an_agent_searches_the_registry_of_the_project() {
    let answer = r#"{"packages":[{"name":"dates","version":"1.0.0","description":"Dates."}]}"#;
    let address = serve(move |asked| {
        let is_search = asked.line.starts_with("GET /api/v1/search?q=dates ");
        (if is_search { 200 } else { 404 }, Vec::new(), answer.as_bytes().to_vec())
    });
    let manifest = format!("{}\n[registries]\ndefault = \"{address}\"\n", support::MANIFEST);
    let project = Project::new(&[("app/rt.toml", &manifest), ("app/src/main.ts", "")]);
    let ask = TOOL.replace("NAME", "rt_registry_search").replace("{}", r#"{"query":"dates"}"#);
    let (_, out) = session(&project, &["-C", "app", "mcp"], std::slice::from_ref(&ask));
    assert!(out[0].contains(&format!("\"structuredContent\":{answer}")), "{}", out[0]);
    let (_, out) = session(&project, &["-C", "app", "mcp", "--offline"], &[ask]);
    assert!(out[0].contains(r#""isError":true"#) && out[0].contains("needs the network"), "{}", out[0]);
}

#[test]
fn it_serves_over_http_only_in_this_machine() {
    let project = Project::app(&[]);
    for address in ["0.0.0.0:0", "192.168.1.1:80", "7777"] {
        let why = format!("`--http` takes an address of this machine, as `127.0.0.1:7777`, and not `{address}`");
        let wrong = Ran::new(2, "", &format!("error: {why}\n\nSee `rt help mcp`.\n"));
        assert_eq!(project.rt(&format!("mcp --http {address}")), wrong);
    }
    let mut child = rt(&project, &["mcp", "--http", "127.0.0.1:0"]).spawn().expect("rt starts");
    let mut line = String::new();
    BufReader::new(child.stderr.take().expect("an output")).read_line(&mut line).expect("the address");
    let address = line.trim().strip_prefix("listening at http://").and_then(|rest| rest.strip_suffix("/mcp"));
    let mut stream = TcpStream::connect(address.expect("an address")).expect("a connection");
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let head = "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nConnection: close";
    write!(stream, "{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).expect("a request");
    let mut out = String::new();
    stream.read_to_string(&mut out).expect("the answer");
    child.kill().expect("rt stops");
    child.wait().expect("rt ends");
    assert!(out.starts_with("HTTP/1.1 200") && out.ends_with(r#""result":{}}"#), "{out}");
}
