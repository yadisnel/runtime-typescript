//! An island that calls a server function, in each program that the commands and the editor make of a project.

mod own_rt;
mod support;

use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Stdio};

use support::{Project, Ran};

const SERVER: &str = "import { action } from \"rt:http\";

export const like = action((_, n: i32): i32 => n + 1);
export const SECRET = 7;
";
const RIGHT: &str = "import { island, type JSX, useAction } from \"rt:ui\";

import { like } from \"./like.server.ts\";

function Button(): JSX.Element {
  const [send] = useAction(like);
  return <button type=\"button\" onClick={() => send(1)}>Like</button>;
}

export const Like = island(Button, { name: \"like\" });
";
const WRONG: &str = "import { island, type JSX } from \"rt:ui\";

import { SECRET } from \"./like.server.ts\";

function Button(): JSX.Element {
  return <button type=\"button\" onClick={() => console.log(SECRET)}>Like</button>;
}

export const Like = island(Button, { name: \"like\" });
";
/// The server function is beside the island that calls it.
const BESIDE: &str = "import { action } from \"rt:http\";
import { island, type JSX, useAction } from \"rt:ui\";

const like = action((_ctx, post: number) => post + 1);

function Button(): JSX.Element {
  const [send] = useAction(like);
  return <button type=\"button\" onClick={() => send(1)}>Like</button>;
}

export const Like = island(Button, { name: \"like\" });
";
const PAGE: &str = "import type { JSX } from \"rt:ui\";

import { Like } from \"../like.tsx\";

export default function Home(): JSX.Element {
  return <Like />;
}
";
/// Its error is the only one of the program of the tests, which needs Linux to go on. `number` takes it out.
const TEST: &str = "import { test, testServer } from \"rt:test\";

test(\"the page\", async () => {
  const server = await testServer();
  const status: string = (await server.fetch(\"/\")).status;
  await server.close();
});
";
const REFUSED: &str = "`SECRET` of src/like.server.ts runs only on the server, and an island imports it.";

/// A project with the island `island`, and `rt` with its library.
fn with_island(island: &str) -> Project {
    let project = Project::app(&[
        ("src/like.server.ts", SERVER),
        ("src/like.tsx", island),
        ("src/routes/index.tsx", PAGE),
        ("tests/page.test.ts", TEST),
    ]);
    project.write("toolchain/bin/keep", b"");
    own_rt::put(&project.0.join("toolchain/bin/rt"));
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    project
}

/// What `rt lsp` writes for an editor that opens `src/like.tsx`.
fn opened(project: &Project, text: &str) -> String {
    let mut child = Command::new(project.0.join("toolchain/bin/rt"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("rt starts");
    let uri = format!("file://{}/src/like.tsx", project.0.display());
    let document = format!(r#"{{"uri":{uri:?},"languageId":"typescriptreact","version":1,"text":{text:?}}}"#);
    let hover = format!(r#"{{"textDocument":{{"uri":{uri:?}}},"position":{{"line":5,"character":28}}}}"#);
    let messages = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#.to_owned(),
        format!(r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":{document}}}}}"#),
        // It checks the file without the rest of its project.
        format!(r#"{{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{hover}}}"#),
        r#"{"jsonrpc":"2.0","method":"textDocument/didSave","params":{}}"#.to_owned(),
        r#"{"jsonrpc":"2.0","id":3,"method":"shutdown"}"#.to_owned(),
        r#"{"jsonrpc":"2.0","method":"exit"}"#.to_owned(),
    ];
    let mut input = child.stdin.take().expect("an input");
    for message in messages {
        write!(input, "Content-Length: {}\r\n\r\n{message}", message.len()).expect("the message");
    }
    drop(input);
    String::from_utf8(child.wait_with_output().expect("rt ends").stdout).expect("UTF-8")
}

#[test]
fn an_island_calls_a_server_function_in_every_program() {
    let project = with_island(RIGHT);
    assert_eq!(project.rt("lint src/like.tsx"), Ran::new(0, "", "linted 1 module: nothing found\n"));
    for command in ["check src/like.tsx", "check src"] {
        let ran = project.rt(command);
        assert_eq!(ran.code, 0, "{command}: {}", ran.err);
    }
    let ran = project.rt("test");
    assert_eq!(ran.err.matches("error[").count(), 1, "{}", ran.err);
    assert!(ran.err.contains("tests/page.test.ts:5:"), "{}", ran.err);
    let told = opened(&project, RIGHT);
    assert!(told.contains("publishDiagnostics") && !told.contains("server-in-client"), "{told}");
}

#[test]
fn a_server_function_beside_its_island_is_one_error_in_the_program() {
    let project = with_island(BESIDE);
    project.write("tests/page.test.ts", TEST.replace("status: string", "status: number").as_bytes());
    let said = "`like` is a server function, which an island cannot have: export it from a `.server.ts` file.";
    for command in ["check", "check src"] {
        let ran = project.rt(command);
        assert_eq!((ran.code, ran.err.matches("error[").count()), (1, 1), "{command}: {}", ran.err);
        assert!(ran.err.contains("src/like.tsx:4:14") && ran.err.contains(said), "{command}: {}", ran.err);
    }
}

#[test]
fn an_island_cannot_have_what_is_only_of_the_server() {
    let project = with_island(WRONG);
    project.write("tests/page.test.ts", TEST.replace("status: string", "status: number").as_bytes());
    for command in ["check src", "check src/like.tsx", "test"] {
        let ran = project.rt(command);
        assert!(ran.code == 1 && ran.err.contains(REFUSED), "{command}: {}", ran.err);
    }
    let told = opened(&project, WRONG);
    assert!(told.contains("module::server-in-client"), "{told}");
}
