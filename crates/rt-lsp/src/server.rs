//! The loop of the server: the life of a session, the open documents, and when the project is checked.

use std::collections::{BTreeSet, VecDeque};
use std::io::{self, BufReader, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use rt_json_core::Value;

use crate::message::{self, ErrorCode, Message, failure, notification, object, request, success};
use crate::overlay::{Document, Overlay};
use crate::uri;

/// How long a document is left alone after a change before it is checked with what it imports.
pub const DEBOUNCE: Duration = Duration::from_millis(100);
/// How long after that check the whole projects are.
pub const SETTLE: Duration = Duration::from_millis(400);

/// The kinds of the messages for the log of the editor.
const LOG_ERROR: i64 = 1;
const LOG_INFO: i64 = 3;
/// The identifier of the request that asks the editor to watch the files, and that of what it asks for.
const WATCHED: &str = "rt/watched";
/// The notification of a change of the files of the disk.
const CHANGED: &str = "workspace/didChangeWatchedFiles";

/// Why a request has no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The code of the error.
    pub code: ErrorCode,
    /// What the editor shows.
    pub message: String,
}

impl Refusal {
    /// The refusal of a request whose parameters are not those of its method.
    #[must_use]
    pub fn parameters() -> Self {
        Self { code: ErrorCode::InvalidParams, message: "the parameters are not those of the method".to_owned() }
    }
}

/// What a check finds in a file: its URI and its diagnostics, as the protocol writes them.
pub type Published = (String, Vec<Value>);

/// What a check gives.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// The files with diagnostics.
    pub files: Vec<Published>,
    /// What the log says of it.
    pub notes: Vec<String>,
}

/// What knows the language, behind the protocol.
pub trait Language {
    /// What it can do, as the answer to `initialize` says it.
    fn capabilities(&self) -> Value;

    /// The folders the editor has open.
    fn open(&mut self, folders: Vec<PathBuf>);

    /// The patterns of the files of the disk that it reads, for the editor to say when one changes.
    fn watched(&self) -> Vec<&'static str>;

    /// Whether it may read the file of a path in the disk.
    fn reads(&self, path: &str) -> bool;

    /// Checks a document that has changed with what it imports, before the whole project: what is found in it. None when
    /// only the whole project says it.
    fn glance(&mut self, path: &str, documents: &Overlay) -> Option<Published>;

    /// Checks the projects of the open documents.
    fn check(&mut self, documents: &Overlay) -> Found;

    /// The answer to a request; none when it does not know the method.
    fn answer(&mut self, method: &str, params: &Value, documents: &Overlay) -> Option<Result<Value, Refusal>>;
}

/// Where a session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Before `initialize`.
    New,
    /// After it.
    Running,
    /// After `shutdown`.
    Closed,
}

/// What is checked when its time comes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Due {
    /// The document of a path that has changed, and the projects after it.
    File(String),
    /// The projects.
    Projects,
}

struct Session<'a, L, W> {
    language: L,
    output: &'a mut W,
    phase: Phase,
    documents: Overlay,
    /// The files with diagnostics in the editor.
    shown: BTreeSet<String>,
    /// What is checked next, and when.
    due: Option<(Instant, Due)>,
    /// Whether the editor says which files of the disk change when it is asked to.
    can_watch: bool,
    /// Whether a file of the disk has changed after the last check.
    is_stale: bool,
}

type Input = io::Result<Option<Vec<u8>>>;

/// Serves one session, until `exit` or the end of the input. It gives the exit code of the protocol: 0 after
/// `shutdown`, and 1 without it.
///
/// # Errors
///
/// Those of the input and of the output, and an input that is not the protocol.
pub fn serve(input: impl Read + Send + 'static, output: &mut impl Write, language: impl Language) -> io::Result<u8> {
    let (sender, received) = channel::<Input>();
    std::thread::Builder::new().name("lsp-input".to_owned()).spawn(move || {
        let mut input = BufReader::new(input);
        loop {
            let message = message::read(&mut input);
            let last = !matches!(message, Ok(Some(_)));
            if sender.send(message).is_err() || last {
                return;
            }
        }
    })?;
    let documents = Overlay::default();
    let (shown, phase) = (BTreeSet::new(), Phase::New);
    let mut session =
        Session { language, output, phase, documents, shown, due: None, can_watch: false, is_stale: false };
    let mut waiting: VecDeque<Input> = VecDeque::new();
    loop {
        waiting.extend(received.try_iter());
        let Some(next) = waiting.pop_front().or_else(|| session.wait(&received)) else {
            session.checked()?;
            continue;
        };
        let Some(text) = next? else { return Ok(u8::from(session.phase != Phase::Closed)) };
        match Message::parse(&text) {
            Ok(Message::Request { id, method, params }) => {
                let answer = if cancelled(&waiting, &id) {
                    failure(id, ErrorCode::Cancelled, "cancelled")
                } else {
                    session.request(id, &method, &params)?
                };
                message::write(session.output, &answer)?;
            }
            Ok(Message::Notification { method, .. }) if method == "exit" => {
                return Ok(u8::from(session.phase != Phase::Closed));
            }
            Ok(Message::Notification { method, params }) => session.notified(&method, &params)?,
            Ok(Message::Response) => {}
            Err(answer) => message::write(session.output, &answer)?,
        }
    }
}

/// Whether a message that waits cancels the request `id`.
fn cancelled(waiting: &VecDeque<Input>, id: &Value) -> bool {
    waiting.iter().filter_map(|input| input.as_ref().ok()?.as_deref()).any(|text| {
        let Ok(Message::Notification { method, params }) = Message::parse(text) else { return false };
        method == "$/cancelRequest" && params.get("id") == Some(id)
    })
}

/// The path, the version and the text of the parameters of a notification about a document.
fn document(params: &Value) -> Option<(String, &Value)> {
    let document = params.get("textDocument")?;
    Some((uri::path(document.get("uri")?.as_str()?)?, document))
}

impl<L: Language, W: Write> Session<'_, L, W> {
    /// The next message; none when it is time to check the documents.
    fn wait(&self, received: &Receiver<Input>) -> Option<Input> {
        let ended = |_| Ok(None);
        let Some((due, _)) = self.due else { return Some(received.recv().unwrap_or_else(ended)) };
        match received.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Ok(None)),
        }
    }

    fn log(&mut self, kind: i64, text: &str) -> io::Result<()> {
        let params = object([("type", kind.into()), ("message", text.into())]);
        message::write(self.output, &notification("window/logMessage", params))
    }

    /// The answer to a request. One that panics has its answer too, and the session goes on.
    fn request(&mut self, id: Value, method: &str, params: &Value) -> io::Result<Value> {
        match (method, self.phase) {
            ("initialize", Phase::New) => {
                self.phase = Phase::Running;
                self.language.open(folders(params));
                self.can_watch = can_watch(params);
                let info = object([("name", "rt".into()), ("version", env!("CARGO_PKG_VERSION").into())]);
                let known = object([("capabilities", self.language.capabilities()), ("serverInfo", info)]);
                return Ok(success(id, known));
            }
            (_, Phase::New) => return Ok(failure(id, ErrorCode::NotInitialized, "`initialize` comes first")),
            ("initialize", _) | (_, Phase::Closed) => {
                return Ok(failure(id, ErrorCode::InvalidRequest, "the session has begun or has ended"));
            }
            ("shutdown", Phase::Running) => {
                self.phase = Phase::Closed;
                self.due = None;
                return Ok(success(id, Value::Null));
            }
            _ => {}
        }
        if self.is_stale {
            self.check()?;
        }
        let answered = catch_unwind(AssertUnwindSafe(|| self.language.answer(method, params, &self.documents)));
        match answered {
            Ok(Some(Ok(result))) => Ok(success(id, result)),
            Ok(Some(Err(refusal))) => Ok(failure(id, refusal.code, &refusal.message)),
            Ok(None) => Ok(failure(id, ErrorCode::MethodNotFound, &format!("no method `{method}`"))),
            Err(panic) => {
                self.log(LOG_ERROR, &format!("`{method}` failed: {}", reason(&*panic)))?;
                Ok(failure(id, ErrorCode::Internal, "the server failed; its log says why"))
            }
        }
    }

    fn notified(&mut self, method: &str, params: &Value) -> io::Result<()> {
        if self.phase != Phase::Running {
            return Ok(());
        }
        match method {
            "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose" => {
                let Some(documents) = self.edited(method, params) else {
                    return self.log(LOG_ERROR, &format!("`{method}` is about no document it can read"));
                };
                self.documents = documents;
                let changed = document(params).filter(|_| method == "textDocument/didChange");
                let next = changed.map_or(Due::Projects, |(path, _)| Due::File(path));
                self.due = Some((Instant::now() + DEBOUNCE, next));
                Ok(())
            }
            "textDocument/didSave" => self.check(),
            "initialized" if self.can_watch => self.watch(),
            CHANGED => {
                if self.has_read(params) {
                    self.is_stale = true;
                    self.due = Some((Instant::now() + DEBOUNCE, Due::Projects));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Asks the editor to say when a file that the language reads changes in the disk.
    fn watch(&mut self) -> io::Result<()> {
        let pattern = |own: &'static str| object([("globPattern", own.into())]);
        let watchers = Value::Array(self.language.watched().into_iter().map(pattern).collect());
        let options = object([("watchers", watchers)]);
        let asked = object([("id", WATCHED.into()), ("method", CHANGED.into()), ("registerOptions", options)]);
        let params = object([("registrations", Value::Array(vec![asked]))]);
        message::write(self.output, &request(WATCHED.into(), "client/registerCapability", params))
    }

    /// Whether some of the files that have changed in the disk is one that a check reads. The editor has the text of
    /// the open documents.
    fn has_read(&self, params: &Value) -> bool {
        let changes = params.get("changes").and_then(Value::as_array).unwrap_or_default();
        let mut paths = changes.iter().filter_map(|change| uri::path(change.get("uri")?.as_str()?));
        paths.any(|path| self.documents.get(&path).is_none() && self.language.reads(&path))
    }

    /// The open documents after a notification; none when it is not right.
    fn edited(&self, method: &str, params: &Value) -> Option<Overlay> {
        let (path, document) = document(params)?;
        if method == "textDocument/didClose" {
            return Some(self.documents.without(&path));
        }
        let version = document.get("version")?.as_i64()?;
        let document = if method == "textDocument/didOpen" {
            Document { version, text: document.get("text")?.as_str()?.to_owned() }
        } else {
            self.documents.get(&path)?.changed(version, params.get("contentChanges")?.as_array()?)?
        };
        Some(self.documents.with(&path, document))
    }

    /// Checks what its time has come for.
    fn checked(&mut self) -> io::Result<()> {
        match self.due.take() {
            Some((_, Due::File(path))) => self.glance(&path),
            Some((_, Due::Projects)) | None => self.check(),
        }
    }

    /// Checks a document that has changed and says what is found in it. What the other files have stays in the editor
    /// until the projects are checked.
    fn glance(&mut self, path: &str) -> io::Result<()> {
        self.due = Some((Instant::now() + SETTLE, Due::Projects));
        match catch_unwind(AssertUnwindSafe(|| self.language.glance(path, &self.documents))) {
            Ok(None) => Ok(()),
            Ok(Some((uri, found))) => {
                let was_shown = self.shown.remove(&uri);
                if found.is_empty() && !was_shown {
                    return Ok(());
                }
                if !found.is_empty() {
                    self.shown.insert(uri.clone());
                }
                self.publish(uri, found)
            }
            Err(panic) => self.log(LOG_ERROR, &format!("the check failed: {}", reason(&*panic))),
        }
    }

    fn publish(&mut self, uri: String, found: Vec<Value>) -> io::Result<()> {
        let params = object([("uri", uri.into()), ("diagnostics", Value::Array(found))]);
        message::write(self.output, &notification("textDocument/publishDiagnostics", params))
    }

    /// Checks the documents and says what is found, and that the files with nothing left have nothing.
    fn check(&mut self) -> io::Result<()> {
        self.due = None;
        self.is_stale = false;
        let started = Instant::now();
        let Found { files: found, notes } =
            match catch_unwind(AssertUnwindSafe(|| self.language.check(&self.documents))) {
                Ok(found) => found,
                Err(panic) => return self.log(LOG_ERROR, &format!("the check failed: {}", reason(&*panic))),
            };
        let with: BTreeSet<String> = found.iter().filter(|(_, d)| !d.is_empty()).map(|(uri, _)| uri.clone()).collect();
        let without = self.shown.difference(&with).map(|uri| (uri.clone(), Vec::new()));
        let all: Vec<Published> = found.into_iter().filter(|(_, d)| !d.is_empty()).chain(without).collect();
        for (uri, diagnostics) in all {
            self.publish(uri, diagnostics)?;
        }
        self.shown = with;
        for note in notes {
            self.log(LOG_INFO, &note)?;
        }
        self.log(LOG_INFO, &format!("checked in {} ms", started.elapsed().as_millis()))
    }
}

/// The text of a panic.
#[must_use]
pub fn reason(panic: &(dyn std::any::Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or("a panic without a message")
}

/// Whether the editor of `initialize` watches the files that the server asks for.
fn can_watch(params: &Value) -> bool {
    let of = || params.get("capabilities")?.get("workspace")?.get("didChangeWatchedFiles")?.get("dynamicRegistration");
    of() == Some(&Value::Bool(true))
}

/// The folders of `initialize`: those of the workspace, or the one of an editor that has only one.
fn folders(params: &Value) -> Vec<PathBuf> {
    let path = |value: &Value| Some(PathBuf::from(uri::path(value.as_str()?)?));
    let all = params.get("workspaceFolders").and_then(Value::as_array).unwrap_or_default();
    let all: Vec<PathBuf> = all.iter().filter_map(|folder| path(folder.get("uri")?)).collect();
    if all.is_empty() { params.get("rootUri").and_then(path).into_iter().collect() } else { all }
}
