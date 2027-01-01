//! A server whose every request panics, for the test of the profile of `rt`.

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use rt_json_core::Value;
use rt_lsp::message::object;
use rt_lsp::overlay::Overlay;
use rt_lsp::server::{Found, Language, Published, Refusal, serve};

struct Failing;

impl Language for Failing {
    fn capabilities(&self) -> Value {
        object([])
    }

    fn open(&mut self, _: Vec<PathBuf>) {}

    fn watched(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn reads(&self, _: &str) -> bool {
        false
    }

    fn glance(&mut self, _: &str, _: &Overlay) -> Option<Published> {
        None
    }

    fn check(&mut self, _: &Overlay) -> Found {
        Found { files: Vec::new(), notes: Vec::new() }
    }

    fn answer(&mut self, method: &str, _: &Value, _: &Overlay) -> Option<Result<Value, Refusal>> {
        panic!("`{method}` broke the handler")
    }
}

fn main() -> io::Result<ExitCode> {
    serve(io::stdin(), &mut io::stdout().lock(), Failing).map(ExitCode::from)
}
