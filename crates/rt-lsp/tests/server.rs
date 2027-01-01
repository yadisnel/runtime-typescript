//! The life of a session, with a language that finds the word `wrong` and fails when it is asked to.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::sleep;

use rt_json_core::{Value, parse};
use rt_lsp::message::{ErrorCode, object, read, write};
use rt_lsp::overlay::Overlay;
use rt_lsp::server::{DEBOUNCE, Found, Language, Published, Refusal, SETTLE, serve};
use rt_lsp::uri;

struct Words {
    folders: Vec<PathBuf>,
}

impl Language for Words {
    fn capabilities(&self) -> Value {
        object([("hoverProvider", true.into())])
    }

    fn open(&mut self, folders: Vec<PathBuf>) {
        self.folders = folders;
    }

    fn watched(&self) -> Vec<&'static str> {
        vec!["**/*.words"]
    }

    fn reads(&self, path: &str) -> bool {
        Path::new(path).extension().is_some_and(|end| end == "words")
    }

    fn glance(&mut self, path: &str, documents: &Overlay) -> Option<Published> {
        let text = &documents.get(path)?.text;
        assert!(!text.contains("broken"), "the glance broke");
        // Only the whole project says what is wrong with a manifest.
        let found = text.matches("wrong").map(Value::from).collect();
        (!text.contains("manifest")).then(|| (uri::of(path), found))
    }

    fn check(&mut self, documents: &Overlay) -> Found {
        let found = |text: &str| text.matches("wrong").map(Value::from).collect();
        let files = documents.iter().map(|(path, document)| (uri::of(path), found(&document.text))).collect();
        Found { files, notes: Vec::new() }
    }

    fn answer(&mut self, method: &str, _: &Value, documents: &Overlay) -> Option<Result<Value, Refusal>> {
        match method {
            "folders" => {
                Some(Ok(Value::Array(self.folders.iter().map(|f| f.to_string_lossy().into_owned().into()).collect())))
            }
            "text" => Some(Ok(documents.iter().map(|(_, d)| d.text.as_str()).collect::<String>().into())),
            "fail" => panic!("the handler broke"),
            "refuse" => Some(Err(Refusal::parameters())),
            _ => None,
        }
    }
}

/// The input of a session, whose messages arrive as the test sends them.
struct Pipe {
    messages: Receiver<Vec<u8>>,
    current: Cursor<Vec<u8>>,
}

impl Read for Pipe {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let read = self.current.read(to)?;
            if read > 0 {
                return Ok(read);
            }
            let Ok(next) = self.messages.recv() else { return Ok(0) };
            self.current = Cursor::new(next);
        }
    }
}

fn wire(messages: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    for text in messages {
        let text = text.replacen('{', r#"{"jsonrpc":"2.0","#, 1);
        write(&mut out, &parse(text.as_bytes()).expect("JSON")).expect("a message");
    }
    out
}

/// What a session answers: its exit code and its messages.
fn session(run: impl FnOnce(&Sender<Vec<u8>>) + Send + 'static) -> (u8, Vec<Value>) {
    let (sender, messages) = channel();
    let client = std::thread::spawn(move || run(&sender));
    let mut output = Vec::new();
    let input = Pipe { messages, current: Cursor::default() };
    let code = serve(input, &mut output, Words { folders: Vec::new() }).expect("a session");
    client.join().expect("the client");
    let mut output = &output[..];
    let next = || read(&mut output).expect("the output").map(|text| parse(&text).expect("JSON"));
    (code, std::iter::from_fn(next).collect())
}

fn all(messages: &[&str]) -> (u8, Vec<Value>) {
    let bytes = wire(messages);
    session(move |sender| sender.send(bytes).expect("the session"))
}

fn answer(messages: &[Value], id: i64) -> &Value {
    messages.iter().find(|m| m.get("id") == Some(&id.into())).expect("an answer")
}

fn code(messages: &[Value], id: i64) -> Option<i64> {
    answer(messages, id).get("error")?.get("code")?.as_i64()
}

/// The diagnostics published, in order: the URI and how many.
fn published(messages: &[Value]) -> Vec<(&str, usize)> {
    let of = |m: &&Value| m.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics");
    let counted = messages.iter().filter(of).filter_map(|m| {
        let params = m.get("params")?;
        Some((params.get("uri")?.as_str()?, params.get("diagnostics")?.as_array()?.len()))
    });
    counted.collect()
}

const START: &str =
    r#"{"id":1,"method":"initialize","params":{"workspaceFolders":[{"uri":"file:///a%20b"},{"uri":"http://c"}]}}"#;
const OPEN: &str = r#"{"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///p/a.ts","version":1,"text":"wrong"}}}"#;
const STOP: &str = r#"{"id":90,"method":"shutdown"}"#;
const EXIT: &str = r#"{"method":"exit"}"#;

#[test]
fn a_session_begins_and_ends_as_the_protocol_says() {
    let (code, messages) = all(&[START, r#"{"id":2,"method":"folders"}"#, STOP, EXIT]);
    assert_eq!((code, messages.len()), (0, 3));
    let known = answer(&messages, 1).get("result").expect("a result");
    assert_eq!(known.get("capabilities"), Some(&object([("hoverProvider", true.into())])));
    assert_eq!(known.get("serverInfo").and_then(|i| i.get("name")), Some(&"rt".into()));
    assert_eq!(answer(&messages, 2).get("result"), Some(&Value::Array(vec!["/a b".into()])));
    assert_eq!(all(&[START, EXIT]).0, 1, "without `shutdown`");
    assert_eq!(all(&[START]).0, 1, "the input ends");
    let root = r#"{"id":1,"method":"initialize","params":{"workspaceFolders":null,"rootUri":"file:///r"}}"#;
    let messages = all(&[root, r#"{"id":2,"method":"folders"}"#]).1;
    assert_eq!(answer(&messages, 2).get("result"), Some(&Value::Array(vec!["/r".into()])));
}

#[test]
fn a_request_out_of_its_place_is_refused() {
    let early = r#"{"id":2,"method":"text"}"#;
    let messages = all(&[early, START, r#"{"id":3,"method":"initialize"}"#, STOP, r#"{"id":4,"method":"text"}"#]).1;
    assert_eq!(code(&messages, 2), Some(ErrorCode::NotInitialized.number()));
    assert_eq!(code(&messages, 3), Some(ErrorCode::InvalidRequest.number()));
    assert_eq!(code(&messages, 4), Some(ErrorCode::InvalidRequest.number()));
}

#[test]
fn a_handler_that_fails_leaves_the_session_running() {
    let messages = all(&[
        START,
        r#"{"id":2,"method":"fail"}"#,
        r#"{"id":3,"method":"unknown"}"#,
        r#"{"id":4,"method":"refuse"}"#,
        r#"{"id":5,"method":"text"}"#,
    ])
    .1;
    assert_eq!(code(&messages, 2), Some(ErrorCode::Internal.number()));
    let logged = messages.iter().filter_map(|m| m.get("params")?.get("message")?.as_str()).collect::<Vec<_>>();
    assert_eq!(logged, ["`fail` failed: the handler broke"]);
    assert_eq!(code(&messages, 3), Some(ErrorCode::MethodNotFound.number()));
    assert_eq!(code(&messages, 4), Some(ErrorCode::InvalidParams.number()));
    assert_eq!(answer(&messages, 5).get("result"), Some(&"".into()));
}

#[test]
fn a_request_that_is_cancelled_before_its_turn_is_not_answered_with_a_result() {
    let cancel = r#"{"method":"$/cancelRequest","params":{"id":2}}"#;
    let messages = all(&[START, r#"{"id":2,"method":"text"}"#, cancel, r#"{"id":3,"method":"text"}"#]).1;
    // The cancellation may arrive after the answer: both are right, and the request has one answer.
    assert_eq!(messages.iter().filter(|m| m.get("id") == Some(&2_i64.into())).count(), 1);
    assert_eq!(code(&messages, 3), None);
}

fn change(version: u32, text: &str) -> String {
    let document = format!(r#"{{"uri":"file:///p/a.ts","version":{version}}}"#);
    format!(
        r#"{{"method":"textDocument/didChange","params":{{"textDocument":{document},"contentChanges":[{{"text":"{text}"}}]}}}}"#
    )
}

#[test]
fn a_change_is_checked_alone_and_the_projects_when_the_editor_rests() {
    let messages = session(move |sender| {
        let send = |messages: &[&str]| sender.send(wire(messages)).expect("the session");
        let other = OPEN.replace("a.ts", "b.ts");
        send(&[START, OPEN, &other, r#"{"method":"textDocument/didSave","params":{}}"#]);
        send(&[&change(2, "wrong wrong")]);
        sleep(DEBOUNCE * 2);
        send(&[&change(3, "right")]);
        sleep(DEBOUNCE * 2);
        send(&[&change(4, "wrong manifest")]);
        sleep(DEBOUNCE * 2);
        send(&[&change(5, "broken")]);
        sleep(DEBOUNCE * 2 + SETTLE);
        send(&[STOP, EXIT]);
    })
    .1;
    let (a, b) = ("file:///p/a.ts", "file:///p/b.ts");
    assert_eq!(published(&messages), [(a, 1), (b, 1), (a, 2), (a, 0), (b, 1)]);
    let logged = messages.iter().filter_map(|m| m.get("params")?.get("message")?.as_str());
    assert_eq!(logged.filter(|line| line.contains("the glance broke")).count(), 1);
}

#[test]
fn the_documents_are_checked_when_they_are_left_alone() {
    let messages = session(move |sender| {
        let send = |messages: &[&str]| sender.send(wire(messages)).expect("the session");
        send(&[START, OPEN, &change(2, "wrong wrong"), &change(3, "wrong wrong wrong")]);
        sleep(DEBOUNCE * 3 + SETTLE);
        send(&[&change(4, "right")]);
        sleep(DEBOUNCE * 3 + SETTLE);
        send(&[&change(5, "wrong"), r#"{"method":"textDocument/didSave","params":{}}"#]);
        send(&[r#"{"method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///p/a.ts"}}}"#]);
        sleep(DEBOUNCE * 5);
        send(&[STOP, EXIT]);
    })
    .1;
    let uri = "file:///p/a.ts";
    assert_eq!(published(&messages), [(uri, 3), (uri, 3), (uri, 0), (uri, 1), (uri, 0)]);
}

#[test]
fn an_editor_that_can_watch_the_files_is_asked_to() {
    let begun = r#"{"method":"initialized","params":{}}"#;
    let asked = |messages: Vec<Value>| messages.into_iter().find(|m| m.get("method").is_some());
    assert_eq!(asked(all(&[START, begun]).1), None);
    let able = r#"{"id":1,"method":"initialize","params":{"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}}}"#;
    let answered = r#"{"id":"rt/watched","result":null}"#;
    let asked = asked(all(&[able, begun, answered, STOP, EXIT]).1).expect("a request");
    let want = r#"{"jsonrpc":"2.0","id":"rt/watched","method":"client/registerCapability","params":{"registrations":[{"id":"rt/watched","method":"workspace/didChangeWatchedFiles","registerOptions":{"watchers":[{"globPattern":"**/*.words"}]}}]}}"#;
    assert_eq!(asked, parse(want.as_bytes()).expect("JSON"));
}

/// The methods and the identifiers of what the server writes after the first check, when some files of the disk change.
fn after_disk(files: &[&str], last: &str) -> Vec<String> {
    let changes: Vec<String> = files.iter().map(|uri| format!(r#"{{"uri":"{uri}","type":2}}"#)).collect();
    let changes =
        format!(r#"{{"method":"workspace/didChangeWatchedFiles","params":{{"changes":[{}]}}}}"#, changes.join(","));
    let save = r#"{"method":"textDocument/didSave","params":{}}"#;
    let messages = all(&[START, OPEN, save, &changes, &changes, last, STOP, EXIT]).1;
    let written = messages.iter().map(|m| match m.get("method").and_then(Value::as_str) {
        Some("window/logMessage") => "checked".to_owned(),
        Some(method) => method.to_owned(),
        None => m.get("id").and_then(Value::as_i64).expect("a number").to_string(),
    });
    let written: Vec<String> = written.collect();
    let first = written.iter().position(|one| one == "checked").expect("the first check");
    written[first + 1..].to_vec()
}

#[test]
fn a_request_after_a_change_of_the_disk_has_the_files_as_they_are() {
    let asked = r#"{"id":2,"method":"text"}"#;
    let shown = "textDocument/publishDiagnostics";
    // Once for all that changed before it.
    assert_eq!(after_disk(&["file:///p/b.words"], asked), [shown, "checked", "2", "90"]);
    assert_eq!(after_disk(&["file:///p/b.txt"], asked), ["2", "90"], "it reads no such file");
    assert_eq!(after_disk(&["file:///p/a.ts", "http://c"], asked), ["2", "90"], "the editor has that one");
}

#[test]
fn a_change_of_the_disk_is_checked_when_the_editor_rests() {
    let messages = session(move |sender| {
        let send = |messages: &[&str]| sender.send(wire(messages)).expect("the session");
        let changed = r#"{"method":"workspace/didChangeWatchedFiles","params":{"changes":[{"uri":"file:///p/b.words","type":1}]}}"#;
        send(&[START, OPEN, r#"{"method":"textDocument/didSave","params":{}}"#, changed, changed]);
        sleep(DEBOUNCE * 3);
        send(&[STOP, EXIT]);
    })
    .1;
    assert_eq!(published(&messages), [("file:///p/a.ts", 1), ("file:///p/a.ts", 1)]);
}

#[test]
fn a_notification_about_a_document_that_is_not_open_is_logged() {
    let change = r#"{"method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///p/b.ts","version":2},"contentChanges":[]}}"#;
    let messages = all(&[START, change, r#"{"id":2,"method":"text"}"#]).1;
    assert_eq!(messages.len(), 3);
    assert_eq!(answer(&messages, 2).get("result"), Some(&"".into()));
}

#[test]
fn files_have_the_names_of_the_editor() {
    let path = "/a b/ñ[id]+1.ts";
    assert_eq!(uri::of(path), "file:///a%20b/%C3%B1%5Bid%5D%2B1.ts");
    assert_eq!(uri::path(&uri::of(path)).as_deref(), Some(path));
    assert_eq!(uri::path("file://localhost/a").as_deref(), Some("/a"));
    for other in ["untitled:a", "file://server/a", "file:///a%2", "file:///%FF", "file:///%00", "file:///%+1"] {
        assert_eq!(uri::path(other), None, "{other}");
    }
}
