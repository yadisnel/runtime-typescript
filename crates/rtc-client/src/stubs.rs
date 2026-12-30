//! The server functions that the islands call (044): in the browser, each one is a stub that asks the server.

use rtc_types::intern::TypeId;
use rtc_types::ir::{FunctionKind, ServerFunctions};

/// The code of a [`Problem`](crate::Problem) of an import of what runs only on the server.
pub const SERVER_IN_CLIENT: &str = "module::server-in-client";
/// What the name of a file that runs only on the server ends with.
const SERVER: [&str; 2] = [".server.ts", ".server.tsx"];

/// A server function in the browser: `const like = <function>("<url>", writer, reader)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stub {
    /// The function of `std/ui/client/fn.ts` that makes it.
    pub function: &'static str,
    /// The path that the browser asks for.
    pub url: String,
    /// The type of its input.
    pub input: TypeId,
    /// The type of its output, or of each value of a stream.
    pub output: TypeId,
}

/// The server functions of a program.
pub trait Stubs {
    /// What the export `name` of `file`, a module that runs only on the server, is in the browser; none is
    /// `module::server-in-client`.
    fn stub(&self, file: usize, name: &str) -> Option<Stub>;
}

/// A program without server functions.
#[derive(Clone, Copy, Debug)]
pub struct NoStubs;

impl Stubs for NoStubs {
    fn stub(&self, _file: usize, _name: &str) -> Option<Stub> {
        None
    }
}

/// The server functions that the checker found, under the path of the application.
#[derive(Clone, Copy, Debug)]
pub struct Functions<'a> {
    /// They; none in a program without them.
    pub all: Option<&'a ServerFunctions>,
    /// `routing.base_path`.
    pub base: &'a str,
}

/// Where the server has them (044 `contracts/wire.md`).
const PATH: &str = "/_rt/fn/";

impl Stubs for Functions<'_> {
    fn stub(&self, file: usize, name: &str) -> Option<Stub> {
        let found = self.all?.all.iter().find(|function| function.file == file && function.export == name)?;
        let function = match found.kind {
            FunctionKind::Query => "query",
            FunctionKind::Action | FunctionKind::Form => "action",
            FunctionKind::Stream => "stream",
        };
        let url = format!("{}{PATH}{}", self.base.trim_end_matches('/'), found.name);
        Some(Stub { function, url, input: found.input, output: found.output })
    }
}

pub(crate) fn is_server_only(name: &str) -> bool {
    SERVER.iter().any(|end| name.ends_with(end))
}
