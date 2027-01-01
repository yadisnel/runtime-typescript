//! The servers of a core that are open. One listens as soon as the program asks for it, and takes connections once the
//! core has run the modules and read its settings.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::future::{Future, poll_fn};
use std::io;
use std::net::SocketAddr;
use std::pin::pin;
use std::rc::Rc;
use std::sync::OnceLock;
use std::task::Poll;
use std::time::Duration;

use rt_http_proto::http2::Protocol;
use rt_runtime::{ListenOptions, Listener, app, core_id, listen as listen_at, spawn, start};
use rt_std_net::{NetError, server_config};

use super::ports::Ports;
use super::{Http2, Own, Wanted, wrong};
use crate::address::Taken;
use crate::drain::Drain;
use crate::fetch_bridge::{self, Limits, Options, accept_all, drain_limit, finish, shared_of};
use crate::secure::Tls;
use crate::waits::Waits;

/// How long a core waits for the port that the first one gets.
const PORT_WAIT: Duration = Duration::from_secs(1);

/// What a test or a script that calls `serve` is told.
const NO_SERVERS: &str = "only a program serves: a test starts a server with `testServer` of `rt:test`";

static PORTS: Ports = Ports::new();
static BASE: OnceLock<Base> = OnceLock::new();

/// What the project says of the servers of its program.
#[derive(Clone, Copy, Debug)]
pub struct Base {
    /// Where one listens that does not say it.
    pub address: fn() -> Result<SocketAddr, String>,
    /// How it serves its connections.
    pub options: fn() -> Result<Options, String>,
    /// The number of a key of `rt.toml`.
    pub number: fn(&str) -> Option<u64>,
    /// Whether the program only checks its configuration, so its servers do not listen.
    pub is_check: bool,
}

/// Lets the program start servers, which are as `base` says.
pub fn set_base(base: Base) {
    let _ = BASE.set(base);
}

/// A server that listens.
struct Running {
    listener: Listener,
    drain: Rc<Drain>,
    /// How long its connections have to finish.
    limit: Cell<Duration>,
    is_stopping: Cell<bool>,
    _address: Taken,
}

#[derive(Default)]
struct Core {
    /// How many servers the program has asked for.
    asked: i64,
    /// Whether the servers take connections.
    has_begun: bool,
    open: BTreeMap<i64, Rc<Running>>,
    /// What [`Base::options`] gave.
    options: Option<Options>,
    /// The tasks that wait for a change of any of these.
    waits: Waits,
}

thread_local! {
    static CORE: RefCell<Core> = RefCell::default();
}

/// Waits until `is_so`, which is asked after each change.
async fn until(is_so: impl Fn(&Core) -> bool) {
    poll_fn(|context| {
        CORE.with_borrow_mut(|core| {
            if is_so(core) {
                return Poll::Ready(());
            }
            core.waits.wait(context);
            Poll::Pending
        })
    })
    .await;
}

/// Lets the servers of this core take connections, also those that the program starts from now on.
pub(crate) fn begin() {
    CORE.with_borrow_mut(|core| {
        core.has_begun = true;
        core.waits.wake();
    });
}

/// Waits until no server of this core is open.
pub(crate) async fn ended() {
    until(|core| core.open.is_empty()).await;
}

/// How the server `number` serves its connections, which `drain` counts.
fn options_of(base: &Base, wanted: &Wanted, number: i64, drain: &Rc<Drain>) -> Result<Options, NetError> {
    let usual = match CORE.with_borrow(|core| core.options.clone()) {
        Some(options) => options,
        None => (base.options)().map_err(wrong)?,
    };
    CORE.with_borrow_mut(|core| core.options = Some(usual.clone()));
    let has_http2 = wanted.http2 != Http2::Off;
    let (tls, https) = match (wanted.tls, usual.https) {
        (Some(config), _) => {
            let config = server_config(config).ok_or_else(|| wrong("the certificate is of no server".to_owned()))?;
            (Some(Tls::new(config, has_http2)), None)
        }
        (None, Some(served)) => (Some(Tls::new(|| served.site.config(), has_http2)), Some(served)),
        (None, None) => (None, None),
    };
    let speaks_both = tls.is_none() && wanted.http2 == Http2::InPlainText;
    let limits = Limits::of(|key| wanted.limit(key).or_else(|| (base.number)(key)));
    let own = Own { number, body: limits.bodies.body, drain: Rc::clone(drain) };
    Ok(Options {
        protocol: if speaks_both { None } else { Some(Protocol::Http1) },
        https,
        tls,
        limits,
        proxies: wanted.proxies.clone().unwrap_or(usual.proxies),
        server: Some(Rc::new(own)),
        ..usual
    })
}

/// Listens on `address`, or on the port that the system chooses for the server `number` when it has the port 0.
fn listener_of(address: SocketAddr, number: i64) -> io::Result<(Listener, SocketAddr)> {
    if address.port() != 0 {
        return Ok((listen_at(address, ListenOptions::default())?, address));
    }
    // The name goes to the process that takes the place of this one.
    let options = || ListenOptions { name: Some(format!("serve {number}")), ..ListenOptions::default() };
    let at = |port| SocketAddr::new(address.ip(), port);
    // The first core asks the system. Another one that waits for nothing, as it is the only one with this server, does
    // too.
    let known = if core_id().0 == 0 { None } else { PORTS.wait(number, PORT_WAIT) };
    if let Some(port) = known {
        return Ok((listen_at(at(port), options())?, at(port)));
    }
    let listener = listen_at(address, options())?;
    let port = listener.local_address()?.port();
    let agreed = PORTS.agree(number, port);
    if agreed == port {
        return Ok((listener, at(port)));
    }
    listener.close();
    Ok((listen_at(at(agreed), options())?, at(agreed)))
}

/// Starts the server that the program wants. Gives its number and its port.
///
/// # Errors
///
/// What is wrong in the options or in the settings of the project, and the error of listening.
pub(super) fn listen(wanted: &Wanted) -> Result<(i64, u16), NetError> {
    let base = BASE.get().ok_or_else(|| wrong(NO_SERVERS.to_owned()))?;
    let number = CORE.with_borrow_mut(|core| {
        core.asked += 1;
        core.asked
    });
    let usual = (base.address)().map_err(wrong)?;
    let address = SocketAddr::new(wanted.host.unwrap_or(usual.ip()), wanted.port.unwrap_or(usual.port()));
    if base.is_check {
        return Ok((number, address.port()));
    }
    let drain = Rc::new(Drain::default());
    let options = options_of(base, wanted, number, &drain)?;
    let refused = |error: io::Error| NetError::system(&error, "listen", &address.to_string());
    // The kernel would share the connections between two servers of the same process at the same address.
    let mut taken = Taken::of(address).map_err(refused)?;
    let (listener, address) = listener_of(address, number).map_err(refused)?;
    taken.is_at(address);
    let limit = Cell::new(drain_limit(&options));
    let running = Rc::new(Running { listener, drain, limit, is_stopping: Cell::new(false), _address: taken });
    CORE.with_borrow_mut(|core| core.open.insert(number, Rc::clone(&running)));
    spawn(run(number, running, address, options));
    Ok((number, address.port()))
}

async fn run(number: i64, running: Rc<Running>, address: SocketAddr, options: Options) {
    until(|core| core.has_begun || running.is_stopping.get()).await;
    if let Some(served) = options.https {
        fetch_bridge::keep_site(served, address, &options, &Rc::default());
    }
    accept_all(&running.listener, &running.drain, shared_of(address, options)).await;
    running.drain.start_alone();
    finish(&running.drain, running.limit.get()).await;
    running.drain.cut();
    CORE.with_borrow_mut(|core| {
        core.open.remove(&number);
        core.waits.wake();
    });
}

/// Stops the server `number`, whose connections have `limit` nanoseconds to finish, and waits for them.
pub(super) async fn stop(number: i64, limit: Option<u64>) {
    let Some(running) = CORE.with_borrow(|core| core.open.get(&number).cloned()) else { return };
    if let Some(limit) = limit {
        running.limit.set(Duration::from_nanos(limit));
    }
    running.is_stopping.set(true);
    running.listener.close();
    CORE.with_borrow_mut(|core| core.waits.wake());
    until(|core| !core.open.contains_key(&number)).await;
}

/// Runs a program that has only servers of its own, until all of them have stopped and it has nothing more to do, or
/// the process is told to end.
pub async fn serve_in_code(options: Options) {
    let limit = drain_limit(&options);
    fetch_bridge::begin(&options).await;
    // The hooks of the start may be what starts the servers.
    app::ready().await;
    let mut done = pin!(async {
        loop {
            start::work_ends(true).await;
            if CORE.with_borrow(|core| core.open.is_empty()) {
                return;
            }
            ended().await;
        }
    });
    let mut told = pin!(async {
        app::ending().await;
        ended().await;
        start::rest_ends(limit).await;
    });
    poll_fn(
        |context| {
            if done.as_mut().poll(context).is_ready() { Poll::Ready(()) } else { told.as_mut().poll(context) }
        },
    )
    .await;
}
