//! The protocol: JSON-RPC 2.0 messages, in the revisions that start with `initialize` and in the one where each request
//! says its own.

use std::io::{self, BufRead, Read as _, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, PoisonError};

use rt_json_core::{Object, Value, to_string};
use rt_lsp::message::{ErrorCode, Message, object, success};
use rt_lsp::server::reason;
use rt_project::pool::deep;

use crate::project::Host;
use crate::prompts::PROMPTS;
use crate::resources::{self, Unread};
use crate::tools::{Effect, TOOLS};

/// The revision where each request carries its version.
pub const MODERN: &str = "2026-07-28";
/// Those that start with `initialize`, the newest first.
pub const LEGACY: [&str; 2] = ["2025-11-25", "2025-06-18"];

/// The members of `_meta` that the protocol names.
pub(crate) const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER: &str = "io.modelcontextprotocol/serverInfo";

/// The error codes that the protocol adds to those of JSON-RPC.
const NO_RESOURCE: i64 = -32002;
pub(crate) const HEADER_MISMATCH: i64 = -32020;
const UNSUPPORTED_VERSION: i64 = -32022;

/// The bytes a message may have.
const MAX_MESSAGE: u64 = 64 << 20;

/// How long a client may keep the lists, which change only with the version of rt.
const KEPT_MS: i64 = 300_000;

const INSTRUCTIONS: &str = "rt compiles a strict subset of TypeScript to one native executable; there is no \
JavaScript engine, npm or Node API. Call `rt_check` after each change, `rt_explain` for a code you do not know, and \
`rt_docs` before you write code that the project or the standard library may have.";

/// The answer to a message.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// The status it has over HTTP.
    pub status: u16,
    /// The response; none for a message that waits for nothing.
    pub body: Option<Value>,
}

/// Which way a request is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Era {
    Legacy,
    Modern,
}

/// Why a request has no result.
pub(crate) struct Refusal {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
    pub status: u16,
}

impl Refusal {
    pub(crate) fn new(code: i64, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), data: None, status: 200 }
    }

    fn parameters(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidParams.number(), message)
    }

    pub(crate) fn with_status(self, status: u16) -> Self {
        Self { status, ..self }
    }

    pub(crate) fn reply(self, id: Value) -> Reply {
        let data = self.data.map(|data| ("data", data));
        let error = [("code", self.code.into()), ("message", self.message.into())].into_iter().chain(data);
        let body = object([("jsonrpc", "2.0".into()), ("id", id), ("error", object(error))]);
        Reply { status: self.status, body: Some(body) }
    }
}

impl Era {
    /// That of a request, by the version of its parameters.
    fn of(method: &str, params: &Value) -> Result<Self, Refusal> {
        let meta = params.get("_meta");
        let Some(version) = meta.and_then(|meta| meta.get(VERSION)) else {
            let is_modern = method == "server/discover";
            let missing = || Refusal::parameters(format!("`{method}` needs `{VERSION}` in `_meta`")).with_status(400);
            return if is_modern { Err(missing()) } else { Ok(Self::Legacy) };
        };
        if version.as_str() != Some(MODERN) {
            let data = object([("supported", Value::Array(vec![MODERN.into()])), ("requested", version.clone())]);
            let refusal = Refusal::new(UNSUPPORTED_VERSION, "this server has not that revision of the protocol");
            return Err(Refusal { data: Some(data), ..refusal.with_status(400) });
        }
        if meta.and_then(|meta| meta.get(CAPABILITIES)).and_then(Value::as_object).is_none() {
            return Err(Refusal::parameters(format!("a request needs `{CAPABILITIES}` in `_meta`")).with_status(400));
        }
        Ok(Self::Modern)
    }

    /// The status over HTTP of a method that does not exist.
    const fn unknown_method(self) -> u16 {
        match self {
            Self::Legacy => 200,
            Self::Modern => 404,
        }
    }

    const fn no_resource(self) -> i64 {
        match self {
            Self::Legacy => NO_RESOURCE,
            Self::Modern => ErrorCode::InvalidParams.number(),
        }
    }
}

/// How long the client may keep a result, and whether others may see it.
#[derive(Clone, Copy, Debug)]
enum Kept {
    /// The protocol does not ask.
    Unsaid,
    /// It is of the version of rt.
    Lists,
    /// It is of the project, which changes at any time.
    Never,
}

/// A result, with how long it is kept.
struct Made(Object, Kept);

impl Made {
    fn of(value: Value, kept: Kept) -> Self {
        match value {
            Value::Object(object) => Self(object, kept),
            _ => Self(Object::new(), kept),
        }
    }

    /// The result as a revision writes it.
    fn shown(self, era: Era) -> Value {
        let Self(mut result, kept) = self;
        if era == Era::Modern {
            result.insert("resultType", "complete");
            result.insert("_meta", object([(SERVER, info())]));
            let kept = match kept {
                Kept::Unsaid => None,
                Kept::Lists => Some((KEPT_MS, "public")),
                Kept::Never => Some((0, "private")),
            };
            if let Some((time, scope)) = kept {
                result.insert("ttlMs", time);
                result.insert("cacheScope", scope);
            }
        }
        result.into()
    }
}

fn info() -> Value {
    object([("name", "rt".into()), ("version", env!("CARGO_PKG_VERSION").into())])
}

fn capabilities() -> Value {
    object(["tools", "resources", "prompts"].map(|name| (name, object([]))))
}

/// The answer to `initialize`: the revision that the client asks for, or the newest of those that start with it.
fn initialized(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = LEGACY.into_iter().find(|version| Some(*version) == asked).unwrap_or(LEGACY[0]);
    object([
        ("protocolVersion", version.into()),
        ("capabilities", capabilities()),
        ("serverInfo", info()),
        ("instructions", INSTRUCTIONS.into()),
    ])
}

fn discovered() -> Value {
    object([
        ("supportedVersions", Value::Array(vec![MODERN.into()])),
        ("capabilities", capabilities()),
        ("instructions", INSTRUCTIONS.into()),
    ])
}

/// A server of one project.
#[derive(Debug)]
pub struct Server {
    host: Host,
    /// Held by the tools that write files, which run one after another.
    writing: Mutex<()>,
}

impl Server {
    /// A server that works in a place.
    #[must_use]
    pub fn new(host: Host) -> Self {
        Self { host, writing: Mutex::new(()) }
    }

    /// The answer to the text of a message.
    #[must_use]
    pub fn reply(&self, text: &[u8]) -> Reply {
        match Message::parse(text) {
            Ok(Message::Request { id, method, params }) => self.request(id, &method, &params),
            Ok(Message::Notification { .. } | Message::Response) => Reply { status: 202, body: None },
            Err(refused) => Reply { status: 400, body: Some(refused) },
        }
    }

    fn request(&self, id: Value, method: &str, params: &Value) -> Reply {
        let result = Era::of(method, params).and_then(|era| Ok(self.result(era, method, params)?.shown(era)));
        match result {
            Ok(result) => Reply { status: 200, body: Some(success(id, result)) },
            Err(refusal) => refusal.reply(id),
        }
    }

    fn result(&self, era: Era, method: &str, params: &Value) -> Result<Made, Refusal> {
        if method.ends_with("/list") && params.get("cursor").is_some() {
            return Err(Refusal::parameters("every list has one page"));
        }
        let list = |name, all| Ok(Made::of(object([(name, Value::Array(all))]), Kept::Lists));
        match (method, era) {
            ("initialize", Era::Legacy) => Ok(Made::of(initialized(params), Kept::Unsaid)),
            ("ping", Era::Legacy) => Ok(Made(Object::new(), Kept::Unsaid)),
            ("server/discover", Era::Modern) => Ok(Made::of(discovered(), Kept::Lists)),
            ("tools/list", _) => list("tools", TOOLS.iter().map(super::tools::Tool::listed).collect()),
            ("prompts/list", _) => list("prompts", PROMPTS.iter().map(super::prompts::Prompt::listed).collect()),
            ("resources/list", _) => Ok(Made::of(resources::listed(), Kept::Lists)),
            ("resources/templates/list", _) => Ok(Made::of(resources::templates(), Kept::Lists)),
            ("tools/call", _) => self.called(params),
            ("prompts/get", _) => self.prompted(params),
            ("resources/read", _) => self.read(era, params),
            _ => {
                let code = ErrorCode::MethodNotFound.number();
                Err(Refusal::new(code, format!("no method `{method}`")).with_status(era.unknown_method()))
            }
        }
    }

    /// The answer to `tools/call`. What stops a tool is told in its result, which the model reads.
    fn called(&self, params: &Value) -> Result<Made, Refusal> {
        let (name, arguments) = named(params)?;
        let tool = TOOLS.iter().find(|tool| tool.name == name);
        let tool = tool.ok_or_else(|| Refusal::parameters(format!("there is no tool `{name}`")))?;
        let made = match tool.input.refuse(&Value::Object(arguments.clone()), "the arguments") {
            Some(wrong) => Err(wrong),
            None => guarded(name, || {
                let _writing = (!matches!(tool.effect, Effect::Reads | Effect::Asks))
                    .then(|| self.writing.lock().unwrap_or_else(PoisonError::into_inner));
                (tool.run)(&self.host, &arguments)
            }),
        };
        let content = |text: String| Value::Array(vec![object([("type", "text".into()), ("text", text.into())])]);
        let result = match made {
            Ok(value) => {
                let text = to_string(&value).unwrap_or_default();
                object([("content", content(text)), ("structuredContent", value), ("isError", false.into())])
            }
            Err(why) => object([("content", content(why)), ("isError", true.into())]),
        };
        Ok(Made::of(result, Kept::Unsaid))
    }

    fn prompted(&self, params: &Value) -> Result<Made, Refusal> {
        let (name, arguments) = named(params)?;
        let prompt = PROMPTS.iter().find(|prompt| prompt.name == name);
        let prompt = prompt.ok_or_else(|| Refusal::parameters(format!("there is no prompt `{name}`")))?;
        let made = guarded(name, || prompt.get(&self.host, &arguments)).map_err(Refusal::parameters)?;
        Ok(Made::of(made, Kept::Unsaid))
    }

    fn read(&self, era: Era, params: &Value) -> Result<Made, Refusal> {
        let uri = params.get("uri").and_then(Value::as_str);
        let uri = uri.ok_or_else(|| Refusal::parameters("the parameters need `uri`"))?;
        let internal = |why: String| Refusal::new(ErrorCode::Internal.number(), why);
        let read = guarded(uri, || Ok(resources::read(&self.host, uri))).map_err(internal)?;
        let read = read.map_err(|unread| match unread {
            Unread::Unknown => Refusal::new(era.no_resource(), format!("there is no resource `{uri}`")),
            Unread::Failed(why) => internal(why),
        })?;
        Ok(Made::of(read, Kept::Never))
    }
}

/// Runs what may meet a defect of the compiler, which stops the request and not the server.
fn guarded<T: Send>(name: &str, work: impl FnOnce() -> Result<T, String> + Send) -> Result<T, String> {
    let done = catch_unwind(AssertUnwindSafe(|| deep(work)));
    done.unwrap_or_else(|panic| Err(format!("rt has a defect that stopped `{name}`: {}", reason(&*panic))))
}

/// The name and the arguments of a tool or of a prompt.
fn named(params: &Value) -> Result<(&str, Object), Refusal> {
    let name = params.get("name").and_then(Value::as_str);
    let name = name.ok_or_else(|| Refusal::parameters("the parameters need `name`"))?;
    match params.get("arguments") {
        None => Ok((name, Object::new())),
        Some(Value::Object(arguments)) => Ok((name, arguments.clone())),
        Some(_) => Err(Refusal::parameters("`arguments` is an object")),
    }
}

/// Serves a session whose messages are lines, until the input ends.
///
/// # Errors
///
/// Those of the input and of the output, and `InvalidData` for a message over the limit.
pub fn serve(input: &mut impl BufRead, output: &mut impl Write, server: &Server) -> io::Result<()> {
    loop {
        let mut line = Vec::new();
        let mut next = input.by_ref().take(MAX_MESSAGE);
        if next.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if next.limit() == 0 && !line.ends_with(b"\n") {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "a message of more than 64 MiB"));
        }
        let text = line.trim_ascii();
        if text.is_empty() {
            continue;
        }
        if let Some(body) = server.reply(text).body {
            let body = to_string(&body).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            writeln!(output, "{body}")?;
            output.flush()?;
        }
    }
}
