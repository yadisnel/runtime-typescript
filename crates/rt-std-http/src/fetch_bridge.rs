//! The server of a program (014 FR-001, FR-002, FR-005): HTTP on every core, whose requests go to the `fetch` of the
//! program, each in an arena of its own.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rt_abi::request_entry::Exchange;
use rt_engine::engine::core::sleep::sleep_steady;
use rt_gc::{Arena, TaskKind};
use rt_http_proto::http1::Request;
pub use rt_http_proto::http2::Protocol;
use rt_http_proto::server::Response;
use rt_runtime::{ListenOptions, Owner, listen, requests, spawn, turn};

use crate::connection::{self, Shared};
use crate::error_page;
pub use crate::limits::Limits;
use crate::message::{problem, received, response};
use crate::routing::Routing;
use crate::sender::Proxies;

const UNAVAILABLE: u16 = 503;
const ACCEPT: &str = "accept";
/// How long a core waits after an error of the system before it accepts again.
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

/// The compiled function that answers the request that [`Exchange::offer`] has just given: it starts the `fetch`, which
/// may go on later.
pub type Handler = fn();

/// How the connections of a server are served.
#[derive(Clone, Debug)]
pub struct Options {
    /// What answers the requests.
    pub handler: Handler,
    /// What the connections speak; without one, their first bytes say it (HTTP/2 with prior knowledge).
    pub protocol: Option<Protocol>,
    /// The limits of the server.
    pub limits: Limits,
    /// Whether a client reads the errors of the program, as in a development build (005 FR-016).
    pub shows_errors: bool,
    /// What the requests find before the program.
    pub routing: Routing,
    /// The proxies that say who their clients are.
    pub proxies: Proxies,
}

/// Serves the connections of this core on `address`, until the server stops accepting them.
///
/// # Errors
///
/// The system error of listening on the address.
pub async fn serve(address: SocketAddr, options: Options) -> io::Result<()> {
    let listener = listen(address, ListenOptions::default())?;
    let shared = Rc::new(Shared { options, host: address.to_string().into(), start: Instant::now() });
    loop {
        match listener.accept().await {
            Ok((stream, peer)) => spawn(connection::serve(stream, peer.ip(), Rc::clone(&shared))),
            // The client left before the server took its connection.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
            // A handover ends the listener, and other errors are of this one connection or pass when others close.
            Err(error) if error.kind() == io::ErrorKind::ConnectionAborted => return Ok(()),
            Err(error) => {
                eprintln!("error: a connection was not accepted: {error}");
                // Without descriptors, the next one would fail at once.
                let _ = sleep_steady(ACCEPT_PAUSE).await;
            }
        }
    }
}

/// What the server answers to `request`, which came from `peer`.
pub(crate) async fn answer(mut request: Request, peer: IpAddr, shared: &Shared) -> (Response, String) {
    let Shared { options, host, .. } = shared;
    if let Some(found) = options.routing.apply(&mut request) {
        return (found, String::new());
    }
    let accept = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(ACCEPT));
    let accept = accept.map(|(_, value)| value.clone()).filter(|_| options.shows_errors);
    let client = options.proxies.client(peer, &request);
    let received = match received(request, &client, host) {
        Ok(received) => received,
        Err(status) => return (Response::problem(status), String::new()),
    };
    // What the log says of a request that fails, and the report of `SIGQUIT` of one under way: its query may have what is not for a log.
    let path = received.url.split(['?', '#']).next().unwrap_or_default();
    let under_way = requests::begin(&format!("{} {path}", received.method));
    let owner = Owner::request();
    let exchange = Rc::new(Exchange::new(received, owner));
    let ended = Arena::run(TaskKind::Request, run(exchange, owner, options.handler)).await;
    match ended {
        Some(Ok(reply)) => response(reply),
        Some(Err(failure)) => {
            if !failure.stack.is_empty() {
                eprintln!("error: {} failed: {}", under_way.name(), failure.stack);
            }
            let answer = if options.shows_errors {
                error_page::answer(failure, &accept.unwrap_or_default())
            } else {
                problem(failure)
            };
            (answer, String::new())
        }
        None => (Response::problem(UNAVAILABLE), String::new()),
    }
}

type Ended = Option<Result<rt_abi::request_entry::Reply, rt_abi::request_entry::Failure>>;

/// Runs the program for a request, in the arena of the task; nothing when there is no memory for its stack. Its arena
/// ends with the task, so the task ends after the code of the request.
async fn run(exchange: Rc<Exchange>, owner: Owner, handler: Handler) -> Ended {
    let given = Rc::clone(&exchange);
    let started = turn(owner, move || {
        given.offer();
        handler();
    });
    started.await.ok()?;
    let reply = exchange.reply().await;
    while owner.is_parked() {
        owner.free().await;
    }
    Some(reply)
}
