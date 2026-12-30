//! A project on disk, and a server over it.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use rt_json_core::{Value, parse, to_string};
use rt_lsp::message::object;
use rt_mcp::project::{Asked, Built, Host, RouteCall};
use rt_mcp::server::Server;

const MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n";

/// A project in a folder of its own, removed at the end of the test.
pub struct Project(pub PathBuf);

impl Project {
    pub fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("rt-mcp-{}-{number}", std::process::id()));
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

    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).expect("the file")
    }

    /// A server whose builds give this.
    pub fn building(&self, built: Built) -> Server {
        let toolchain = self.0.join("toolchain");
        let test = Box::new(|_: &Asked| Ok(Value::Null));
        Server::new(Host {
            folder: self.0.clone(),
            manifest: None,
            toolchain,
            build: Box::new(move |_| built.clone()),
            test,
            route: Box::new(|call| Ok(answer(call))),
            search: Box::new(|words| found(words)),
        })
    }

    /// A server whose tests give what `test` does.
    pub fn testing(&self, test: rt_mcp::project::Test) -> Server {
        let build = Box::new(|_| Built::default());
        Server::new(Host {
            folder: self.0.clone(),
            manifest: None,
            toolchain: self.0.join("toolchain"),
            build,
            test,
            route: Box::new(|call| Ok(answer(call))),
            search: Box::new(|words| found(words)),
        })
    }

    pub fn server(&self) -> Server {
        self.building(Built::default())
    }

    /// What a tool answers; the reason when it fails.
    pub fn call(&self, tool: &str, arguments: &str) -> Result<Value, String> {
        called(&self.server(), tool, arguments)
    }
}

/// An application that answers with the request that it got.
fn answer(call: &RouteCall) -> Value {
    let headers = object(call.headers.iter().map(|(name, value)| (name.as_str(), value.as_str().into())));
    let body = format!("{} {} {}", call.method, call.path, call.body.as_deref().unwrap_or("-"));
    object([("status", 200_i64.into()), ("headers", headers), ("body", body.into())])
}

/// A registry with a package for any words but `none`.
fn found(words: &str) -> Result<Value, String> {
    if words == "none" {
        return Err("the registry does not answer".to_owned());
    }
    let package = [("name", words.into()), ("version", "1.0.0".into()), ("description", "Dates.".into())];
    Ok(object([("packages", Value::Array(vec![object(package)]))]))
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The value of a JSON text.
pub fn json(text: &str) -> Value {
    parse(text.as_bytes()).expect("JSON")
}

/// The value at a path of names and indexes, as `tools/0/name`.
pub fn at<'v>(value: &'v Value, path: &str) -> &'v Value {
    path.split('/').fold(value, |value, step| match step.parse::<usize>() {
        Ok(index) => value.as_array().and_then(|all| all.get(index)).unwrap_or(&Value::Null),
        Err(_) => value.get(step).unwrap_or(&Value::Null),
    })
}

pub fn text<'v>(value: &'v Value, path: &str) -> &'v str {
    at(value, path).as_str().unwrap_or_else(|| panic!("no text at `{path}` of {value:?}"))
}

/// The answer to a request of the revisions that start with `initialize`.
pub fn ask(server: &Server, method: &str, params: &str) -> Value {
    let message = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#);
    server.reply(message.as_bytes()).body.expect("an answer")
}

/// What a tool answers. The text says the same as the structured content.
pub fn called(server: &Server, tool: &str, arguments: &str) -> Result<Value, String> {
    let answer = ask(server, "tools/call", &format!(r#"{{"name":"{tool}","arguments":{arguments}}}"#));
    let said = text(&answer, "result/content/0/text").to_owned();
    if at(&answer, "result/isError").as_bool() == Some(true) {
        return Err(said);
    }
    let made = at(&answer, "result/structuredContent").clone();
    assert_eq!(said, to_string(&made).expect("JSON"));
    Ok(made)
}

/// The parameters of a request of the revision 2026-07-28.
pub fn modern(version: &str, more: &[(&str, Value)]) -> String {
    let meta = object([
        ("io.modelcontextprotocol/protocolVersion", version.into()),
        ("io.modelcontextprotocol/clientCapabilities", object([])),
    ]);
    let all = more.iter().cloned().chain([("_meta", meta)]);
    to_string(&object(all)).expect("JSON")
}
