//! `rt lsp`: the server of the editors, over standard input and output (064).

use std::io;

use rt_lsp::language::Projects;
use rt_lsp::server::serve;

use crate::args::Invocation;
use crate::commands::{Output, exit};

/// Serves one session. The output is only that of the protocol, so what goes wrong is told in standard error.
pub fn run(_: &Invocation) -> Output {
    match serve(io::stdin(), &mut io::stdout().lock(), Projects::default()) {
        Ok(code) => Output { code, ..Output::default() },
        Err(error) => Output::error(&format!("the session of the editor ended: {error}"), exit::FAILURE),
    }
}
