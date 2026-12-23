//! `rt mcp`: the server of the coding agents, over standard input and output or over HTTP (064 FR-007).

use std::io::{self, Write as _};
use std::net::{SocketAddr, TcpListener};

use rt_json_core::parse;
use rt_mcp::http::{self, PATH, is_local};
use rt_mcp::project::{Built, Host};
use rt_mcp::server::{Server, serve};
use rt_project::project::toolchain;

use crate::args::{Invocation, UsageError};
use crate::commands::{self, Output, exit};

/// Serves until the client goes away, or until the program is stopped with `--http`.
pub fn run(invocation: &Invocation) -> Output {
    let server = Server::new(host(invocation));
    let Some(address) = invocation.value("--http") else {
        return ended(serve(&mut io::stdin().lock(), &mut io::stdout().lock(), &server));
    };
    match address.parse::<SocketAddr>() {
        Ok(address) if is_local(&address) => over_http(address, &server),
        _ => {
            let message =
                format!("`--http` takes an address of this machine, as `127.0.0.1:7777`, and not `{address}`");
            Output::usage(&UsageError { message, command: Some("mcp") })
        }
    }
}

fn ended(served: io::Result<()>) -> Output {
    match served {
        Ok(()) => Output::default(),
        Err(error) => Output::error(&format!("the session of the agent ended: {error}"), exit::FAILURE),
    }
}

fn over_http(address: SocketAddr, server: &Server) -> Output {
    let listening = TcpListener::bind(address).and_then(|listener| Ok((listener.local_addr()?, listener)));
    let (address, listener) = match listening {
        Ok(listening) => listening,
        Err(error) => return Output::error(&format!("cannot listen at `{address}`: {error}"), exit::ENVIRONMENT),
    };
    // Without a standard error there is nobody to tell the address to.
    let _ = writeln!(io::stderr(), "listening at http://{address}{PATH}");
    ended(http::serve(&listener, server))
}

fn host(invocation: &Invocation) -> Host {
    let manifest = invocation.value("--manifest-path").map(str::to_owned);
    let folder = invocation.folder().to_owned();
    let mut build = vec!["build".to_owned(), "--format".to_owned(), "json".to_owned()];
    build.extend(["-C".to_owned(), folder.to_string_lossy().into_owned()]);
    build.extend(manifest.iter().flat_map(|path| ["--manifest-path".to_owned(), path.clone()]));
    Host { folder, manifest, toolchain: toolchain(), build: Box::new(move || built(&build)) }
}

/// What `rt build` gives, run in this process.
fn built(arguments: &[String]) -> Built {
    let output = commands::run(arguments);
    let diagnostics = output.out.lines().filter_map(|line| parse(line.as_bytes()).ok()).collect();
    Built { ok: output.code == exit::SUCCESS, diagnostics, said: output.err }
}
