//! The server functions that the islands call: in the browser, each one is a stub that asks the server.

use rtc_types::WireForm;
use rtc_types::ir::ServerFunction;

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
    /// How its input goes through the network.
    pub input: WireForm,
    /// How its output goes, or each value of a stream.
    pub output: WireForm,
}

/// The server functions of a program.
pub trait Stubs {
    /// What the export `name` of `file`, a module that runs only on the server, is in the browser; none is
    /// `module::server-in-client`.
    fn stub(&self, file: usize, name: &str) -> Option<Stub>;

    /// The forms that those of the stubs name by their place.
    fn forms(&self) -> &[WireForm] {
        &[]
    }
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
    /// They, with the names that the server gives them.
    pub all: &'a [ServerFunction],
    /// The forms that theirs name by their place.
    pub forms: &'a [WireForm],
    /// `routing.base_path`.
    pub base: &'a str,
}

/// Where the server has them (`contracts/wire.md`).
const PATH: &str = "/_rt/fn/";

impl Stubs for Functions<'_> {
    fn stub(&self, file: usize, name: &str) -> Option<Stub> {
        let found = self.all.iter().find(|function| function.file == file && function.export == name)?;
        let url = format!("{}{PATH}{}", self.base.trim_end_matches('/'), found.name);
        let (input, output) = (found.input_form.clone(), found.output_form.clone());
        Some(Stub { function: found.kind.name(), url, input, output })
    }

    fn forms(&self) -> &[WireForm] {
        self.forms
    }
}

pub(crate) fn is_server_only(name: &str) -> bool {
    SERVER.iter().any(|end| name.ends_with(end))
}
