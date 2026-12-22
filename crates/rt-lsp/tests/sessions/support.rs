//! A project on disk, and a session of the server over it.

use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use rt_json_core::Value;
use rt_lsp::language::Projects;
use rt_lsp::message::{object, read, write};
use rt_lsp::server::serve;
use rt_lsp::uri;
use rtc_diag::source_map::LineIndex;

const MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n";

/// A project in a folder of its own, removed at the end of the test.
pub struct Project(PathBuf);

impl Project {
    pub fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("rt-lsp-{}-{number}", std::process::id()));
        fs::create_dir_all(&folder).expect("the folder");
        let project = Self(folder);
        project.write("rt.toml", MANIFEST);
        for (path, text) in files {
            project.write(path, text);
        }
        project
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        fs::write(path, text).expect("the file");
    }

    /// The URI of a file.
    pub fn uri(&self, path: &str) -> String {
        uri::of(self.0.join(path).to_str().expect("UTF-8"))
    }

    /// The document of the parameters of a request.
    pub fn document(&self, path: &str) -> Value {
        object([("uri", self.uri(path).into())])
    }

    /// A session that opens these files, with their text, and makes these requests, numbered from 1.
    pub fn session(&self, open: &[(&str, &str)], requests: &[(&str, Value)]) -> Session {
        let mut messages = vec![request(0, "initialize", object([]))];
        for (path, text) in open {
            let document = object([
                ("uri", self.uri(path).into()),
                ("languageId", "typescript".into()),
                ("version", 1_i64.into()),
                ("text", (*text).into()),
            ]);
            messages.push(sent("textDocument/didOpen", object([("textDocument", document)])));
        }
        messages.push(sent("textDocument/didSave", object([])));
        messages.extend((1..).zip(requests).map(|(id, (method, params))| request(id, method, params.clone())));
        messages.push(request(-1, "shutdown", Value::Null));
        messages.push(sent("exit", Value::Null));
        Session::of(&messages)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn sent(method: &str, params: Value) -> Value {
    object([("jsonrpc", "2.0".into()), ("method", method.into()), ("params", params)])
}

pub fn request(id: i64, method: &str, params: Value) -> Value {
    object([("jsonrpc", "2.0".into()), ("id", id.into()), ("method", method.into()), ("params", params)])
}

/// What the server answered.
pub struct Session(Vec<Value>);

impl Session {
    pub fn of(messages: &[Value]) -> Self {
        let mut input = Vec::new();
        for message in messages {
            write(&mut input, message).expect("a message");
        }
        let mut output = Vec::new();
        assert_eq!(serve(Cursor::new(input), &mut output, Projects::default()).expect("a session"), 0);
        let mut output = &output[..];
        let next = || read(&mut output).expect("the output").map(|text| rt_json_core::parse(&text).expect("JSON"));
        Self(std::iter::from_fn(next).collect())
    }

    /// The result of the request `id`.
    pub fn result(&self, id: i64) -> &Value {
        let answer = self.0.iter().find(|m| m.get("id") == Some(&id.into())).expect("an answer");
        answer.get("result").unwrap_or_else(|| panic!("no result: {answer:?}"))
    }

    /// Whether the request `id` was refused with an error.
    pub fn refused(&self, id: i64) -> bool {
        self.0.iter().any(|m| m.get("id") == Some(&id.into()) && m.get("error").is_some())
    }

    fn all(&self, method: &str) -> impl Iterator<Item = &Value> {
        self.0
            .iter()
            .filter(move |m| m.get("method").and_then(Value::as_str) == Some(method))
            .filter_map(|m| m.get("params"))
    }

    /// The last diagnostics published of a file; none when nothing was published.
    pub fn diagnostics(&self, uri: &str) -> Option<&[Value]> {
        let of_file = |params: &&Value| params.get("uri").and_then(Value::as_str) == Some(uri);
        self.all("textDocument/publishDiagnostics").filter(of_file).last()?.get("diagnostics")?.as_array()
    }

    /// The codes of those diagnostics, with the text under each one.
    pub fn found(&self, uri: &str, text: &str) -> Vec<(String, String)> {
        let each = |d: &Value| (string(d, "code"), under(text, d.get("range").expect("a range")));
        self.diagnostics(uri).unwrap_or_default().iter().map(each).collect()
    }

    /// The lines of the log.
    pub fn log(&self) -> Vec<String> {
        self.all("window/logMessage").map(|params| string(params, "message")).collect()
    }
}

pub fn string(value: &Value, name: &str) -> String {
    value.get(name).and_then(Value::as_str).unwrap_or_else(|| panic!("no `{name}` in {value:?}")).to_owned()
}

/// The text of a range.
pub fn under(text: &str, range: &Value) -> String {
    let (start, end) = rt_lsp::overlay::bytes(&LineIndex::new(text), range).expect("a range");
    text[start as usize..end as usize].to_owned()
}

/// The position of the first `needle` in a text.
pub fn at(text: &str, needle: &str) -> Value {
    let offset = text.find(needle).unwrap_or_else(|| panic!("no `{needle}`"));
    rt_lsp::overlay::position(&LineIndex::new(text), u32::try_from(offset).expect("a short text"))
}

/// The range of the first `needle` in a text.
pub fn over(text: &str, needle: &str) -> Value {
    let start = u32::try_from(text.find(needle).unwrap_or_else(|| panic!("no `{needle}`"))).expect("a short text");
    let end = start + u32::try_from(needle.len()).expect("a short text");
    rt_lsp::overlay::range(&LineIndex::new(text), (start, end))
}

/// The text after the edits of a `WorkspaceEdit` for a file, or of a list of edits.
pub fn edited(text: &str, edits: &[Value]) -> String {
    let index = LineIndex::new(text);
    let place =
        |edit: &Value| rt_lsp::overlay::bytes(&index, edit.get("range").expect("a range")).expect("a right range");
    let mut edits: Vec<_> = edits.iter().map(|edit| (place(edit), string(edit, "newText"))).collect();
    edits.sort();
    edits.iter().rev().fold(text.to_owned(), |text, ((start, end), new)| {
        [&text[..*start as usize], new, &text[*end as usize..]].concat()
    })
}

/// The edits of a `WorkspaceEdit` in a file.
pub fn edits<'v>(edit: &'v Value, uri: &str) -> &'v [Value] {
    edit.get("changes").and_then(|c| c.get(uri)).and_then(Value::as_array).unwrap_or_default()
}
