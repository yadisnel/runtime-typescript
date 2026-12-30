//! `rt mcp`: the server of the coding agents, over standard input and output or over HTTP (064 FR-007).

use std::io::{self, Write as _};
use std::net::{SocketAddr, TcpListener};

use rt_json_core::{Value, parse};
use rt_lsp::message::object;
use rt_mcp::http::{self, PATH, is_local};
use rt_mcp::project::{Asked, Built, Host, RouteCall, why};
use rt_mcp::server::{Server, serve};
use rt_pkg::registry::Registries;
use rt_pkg::store::user_cache;
use rt_project::project::toolchain;

use crate::args::{self, Invocation, UsageError};
use crate::cmd::login::{Stopped, registry};
use crate::cmd::test::route;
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
    let command = |words: &[&str]| -> Vec<String> {
        let manifest = manifest.iter().flat_map(|path| ["--manifest-path", path]);
        let place = ["-C", &folder.to_string_lossy()].map(str::to_owned);
        words.iter().copied().chain(manifest).map(str::to_owned).chain(place).collect()
    };
    let (build, test) = (command(&["build", "--format", "json"]), command(&["test", "--json"]));
    let (build, test) =
        (Box::new(move |release| built(&build, release)), Box::new(move |asked: &Asked| tested(&test, asked)));
    let route = command(&["test"]);
    let route = Box::new(move |call: &RouteCall| {
        let invocation = args::parse(&route).map_err(|error| error.message)?;
        route::call(&invocation, call)
    });
    let asking = command(if invocation.offline() { &["mcp", "--offline"] } else { &["mcp"] });
    let search = Box::new(move |words: &str| {
        let invocation = args::parse(&asking).map_err(|error| error.message)?;
        found(&invocation, words)
    });
    Host { folder, manifest, toolchain: toolchain(), build, test, route, search }
}

/// The packages that the registry of the project finds.
fn found(invocation: &Invocation, words: &str) -> Result<Value, String> {
    let address = registry(invocation).map_err(|stopped| match stopped {
        Stopped::Project(error) => why(&error),
        Stopped::Usage(message) | Stopped::Refused(message) | Stopped::Machine(message) => message,
    })?;
    let cache = user_cache().ok_or("`HOME` is not set")?;
    let found = Registries::new(cache, invocation.offline()).search(&address, words).map_err(|error| why(&error))?;
    let shown = found.into_iter().map(|package| {
        object([
            ("name", package.name.into()),
            ("version", package.version.into()),
            ("description", package.description.into()),
        ])
    });
    Ok(object([("packages", Value::Array(shown.collect()))]))
}

/// The report of `rt test`, run in this process; without one, what the command says.
fn tested(command: &[String], asked: &Asked) -> Result<Value, String> {
    let filter = asked.filter.iter().flat_map(|filter| ["--filter".to_owned(), filter.clone()]);
    // A path is never an option, whatever it starts with.
    let paths = asked.paths.iter().map(|path| if path.starts_with('-') { format!("./{path}") } else { path.clone() });
    let output = commands::run(&command.iter().cloned().chain(filter).chain(paths).collect::<Vec<_>>());
    let report = parse(output.out.as_bytes()).ok().filter(|report| report.get("files").is_some());
    report.ok_or_else(|| (output.out + &output.err).trim().to_owned())
}

/// What `rt build` gives, run in this process.
fn built(command: &[String], release: bool) -> Built {
    let release = release.then(|| "--release".to_owned());
    let output = commands::run(&command.iter().cloned().chain(release).collect::<Vec<_>>());
    let diagnostics = output.out.lines().filter_map(|line| parse(line.as_bytes()).ok()).collect();
    Built { ok: output.code == exit::SUCCESS, diagnostics, said: output.err }
}
