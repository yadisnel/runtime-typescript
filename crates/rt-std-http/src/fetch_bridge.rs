//! The server of a program: HTTP on every core, whose requests go to the `fetch` of the
//! program, each in an arena of its own.

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use rt_abi::console_entry::complain;
use rt_abi::request_entry::{Exchange, Failure, Left, Reply};
use rt_engine::engine::core::sleep::sleep_steady;
use rt_gc::{Arena, TaskKind};
use rt_http_proto::http1::Request;
pub use rt_http_proto::http2::Protocol;
use rt_http_proto::server::Response;
use rt_runtime::{Alarm, ListenOptions, Listener, Owner, app, core_id, listen, requests, spawn, spawn_blocking, turn};
use rt_std_assets::pages::Page;

use crate::accepted::Accepted;
use crate::address::Taken;
use crate::assets::{FileBody, ServedAssets};
use crate::connection::{self, Asking, Shared};
use crate::dev::{self, Dev};
use crate::dev_link;
use crate::drain::Drain;
use crate::elsewhere;
use crate::error_page;
use crate::files::{Opened, marked, select};
use crate::health::{self, Health, NoProfile, Told};
use crate::https::redirect;
use crate::https::{Keeping, Renewing, Served, now};
pub use crate::limits::Limits;
use crate::message::{problem, received, response};
use crate::request_log::RequestLog;
use crate::routing::{Found, Routing};
use crate::secure::Tls;
use crate::security::{Allowed, Security};
use crate::sender::{Client, Proxies};
use crate::sending::Sending;
use crate::servers::{self, Own};
use crate::shell::Shell;
use crate::stills;
use crate::target::settle;

const UNAVAILABLE: u16 = 503;
const FORBIDDEN: u16 = 403;
const HTTPS: &str = "https";
const ACCEPT: &str = "accept";
/// How long a request that has ended may take to give back what it holds, such as a connection with a transaction.
const GRACE: Duration = Duration::from_secs(5);
/// How long a core waits after an error of the system before it accepts again.
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);
/// How often the server looks whether the files of its certificate have changed.
const FILES_PAUSE: Duration = Duration::from_secs(60);

/// The compiled function that answers the request that [`Exchange::offer`] has just given: it starts the `fetch`, which
/// may go on later.
pub type Handler = fn();

/// What samples the cores for a time and gives the profile, in the format of `pprof`.
pub type Profiler = fn(Duration) -> Later<Result<Vec<u8>, NoProfile>>;

/// What an inspector gives when it ends.
pub type Later<T> = Pin<Box<dyn Future<Output = T>>>;

/// What looks into the cores for who asks for it.
#[derive(Clone, Copy, Debug)]
pub struct Inspectors {
    /// What makes a profile of the cores.
    pub profile: Profiler,
    /// What gives what their heaps hold, in JSON.
    pub heap: fn() -> Later<Vec<u8>>,
}

/// How the connections of a server are served.
#[derive(Clone, Debug)]
pub struct Options {
    /// What answers the requests.
    pub handler: Handler,
    /// What the connections speak; without one, their first bytes say it (HTTP/2 with prior knowledge).
    pub protocol: Option<Protocol>,
    /// The certificate of a server with TLS, whose clients choose the protocol.
    pub https: Option<&'static Served>,
    /// What the connections get in place of the certificate of `https`.
    pub tls: Option<Tls>,
    /// The server of the program that this one is, unless it is the one of `src/main.ts`.
    pub server: Option<Rc<Own>>,
    /// For the port of plain HTTP, the site and the port of HTTPS where it sends its clients.
    pub redirects: Option<(&'static Served, u16)>,
    /// The limits of the server.
    pub limits: Limits,
    /// Whether a client reads the errors of the program, as in a development build.
    pub shows_errors: bool,
    /// The files that the program serves.
    pub assets: ServedAssets,
    /// What the requests find before the program.
    pub routing: Routing,
    /// The proxies that say who their clients are.
    pub proxies: Proxies,
    /// The paths that say how the process is.
    pub health: Health,
    /// What looks into the cores.
    pub inspectors: Inspectors,
    /// The `rt dev` that started the program, in a development build.
    pub dev: Option<Dev>,
    /// The headers that protect who reads the answers.
    pub security: Security,
    /// The lines that the requests leave in the log.
    pub log: RequestLog,
}

/// Serves the connections of this core on `address`, until the server stops accepting them and those that are open
/// finish, or their time does.
///
/// # Errors
///
/// The system error of listening on the address.
pub async fn serve(address: SocketAddr, options: Options) -> io::Result<()> {
    let mut taken = Taken::of(address)?;
    let listener = listen(address, ListenOptions::default())?;
    taken.is_at(listener.local_address()?);
    begin(&options).await;
    let limit = drain_limit(&options);
    let drain = Rc::new(Drain::default());
    if let Some(served) = options.https {
        keep_site(served, address, &options, &drain);
    }
    accept_all(&listener, &drain, shared_of(address, options)).await;
    drain.start();
    finish(&drain, limit).await;
    drop(taken);
    // Those that the program started end with the process too.
    servers::ended().await;
    Ok(())
}

/// Runs the hooks of the start of this core, whose servers take connections from now on, or once the process before leaves
/// them.
pub(crate) async fn begin(options: &Options) {
    options.limits.bodies.enter();
    let is_replacing = app::is_replacing();
    let starts = async {
        app::start_hooks().await;
        app::core_is_ready();
    };
    if is_replacing {
        // The process before answers until this one is ready.
        starts.await;
        app::ready().await;
    } else {
        spawn(starts);
    }
    if core_id().0 == 0
        && let Some(dev) = &options.dev
    {
        dev_link::follow(dev.socket.clone());
    }
    servers::begin();
}

/// How long the connections of a server have to finish.
pub(crate) fn drain_limit(options: &Options) -> Duration {
    let longest = if options.dev.is_some() { dev::DRAIN_MS } else { u64::MAX };
    Duration::from_millis(options.limits.drain_ms.min(longest))
}

thread_local! {
    /// Whether a server of this core keeps the certificate of the project.
    static KEEPS: Cell<bool> = const { Cell::new(false) };
}

/// Keeps the certificate of the project and sends to HTTPS who comes to the port of plain HTTP. The first server that has
/// the certificate, at `address`, does it for all.
pub(crate) fn keep_site(served: &'static Served, address: SocketAddr, options: &Options, drain: &Rc<Drain>) {
    if KEEPS.replace(true) {
        return;
    }
    if core_id().0 == 0 {
        spawn(keep(served));
    }
    if let Some(port) = served.http_port {
        listen_plain(SocketAddr::new(address.ip(), port), address.port(), options, drain);
    }
}

pub(crate) fn shared_of(address: SocketAddr, options: Options) -> Rc<Shared> {
    let log = RefCell::new(options.log.clone());
    Rc::new(Shared { options, log, host: address.to_string().into(), start: Instant::now() })
}

/// Listens on `address`, the port of plain HTTP of a server whose HTTPS is on `port`. The server goes on without it.
fn listen_plain(address: SocketAddr, port: u16, options: &Options, drain: &Rc<Drain>) {
    let listener = match listen(address, ListenOptions::default()) {
        Ok(listener) => listener,
        Err(error) => {
            if core_id().0 == 0 {
                eprintln!("warning: nobody redirects to HTTPS: the server cannot listen on {address}: {error}");
            }
            return;
        }
    };
    let redirects = options.https.map(|served| (served, port));
    let protocol = Some(Protocol::Http1);
    let shared = shared_of(address, Options { https: None, tls: None, redirects, protocol, ..options.clone() });
    let drain = Rc::clone(drain);
    spawn(async move { accept_all(&listener, &drain, shared).await });
}

/// Keeps the certificate of the process until it ends.
async fn keep(served: &'static Served) {
    match &served.keeping {
        Keeping::Files(files) => {
            let mut last = None;
            loop {
                let read =
                    spawn_blocking(|| files.read()).await.unwrap_or_else(|_| Err("the reading failed".to_owned()));
                // The first time the server has just read them.
                if last.as_ref().is_some_and(|last| *last != read)
                    && let Err(error) = read.as_ref().map_err(Clone::clone).and_then(|texts| files.serve(texts))
                {
                    complain(&format!("warning: the server goes on with the certificate that it has: {error}"));
                }
                last = Some(read);
                let _ = sleep_steady(FILES_PAUSE).await;
            }
        }
        Keeping::Authority { settings, folder, roots, storage } => {
            let site = Arc::clone(&served.site);
            let mut renewing = Renewing::new(settings.clone(), folder.clone(), roots.clone(), site);
            loop {
                let before = renewing.status.clone();
                let (wait, lines) = renewing.step(now()).await;
                for line in lines {
                    complain(&line);
                }
                let status = renewing.status.clone();
                if status != before
                    && let Ok(Err(error)) = spawn_blocking(move || status.write(storage)).await
                {
                    complain(&format!("warning: `rt tls status` has old data: {error}"));
                }
                let _ = sleep_steady(wait).await;
            }
        }
    }
}

/// Serves the connections of `listener` until it stops accepting them.
pub(crate) async fn accept_all(listener: &Listener, drain: &Rc<Drain>, shared: Rc<Shared>) {
    loop {
        match listener.accept().await {
            Ok((stream, peer)) => spawn(connection::serve(stream, (peer.ip(), drain.enter()), Rc::clone(&shared))),
            // The client left before the server took its connection.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
            // A handover ends the listener, and other errors are of this one connection or pass when others close.
            Err(error) if error.kind() == io::ErrorKind::ConnectionAborted => break,
            Err(error) => {
                complain(&format!("error: a connection was not accepted: {error}"));
                // Without descriptors, the next one would fail at once.
                let _ = sleep_steady(ACCEPT_PAUSE).await;
            }
        }
    }
}

/// Waits for the connections that are open, and no more than `limit`.
pub(crate) async fn finish(drain: &Drain, limit: Duration) {
    let mut finished = pin!(drain.finished());
    let mut alarm = Alarm::default();
    alarm.set(limit);
    poll_fn(
        |context| if finished.as_mut().poll(context).is_ready() { Poll::Ready(()) } else { alarm.poll_rung(context) },
    )
    .await;
    if drain.open() > 0 {
        complain(&format!("warning: {} connections did not finish in {limit:?}", drain.open()));
    }
}

/// The body of an answer that is not in it.
#[derive(Debug)]
pub(crate) enum Apart {
    /// The bytes of a file.
    File(FileBody),
    /// What the program gives in chunks.
    Stream(Rc<Sending>),
    /// A WebSocket, in place of a body.
    Socket(Rc<Accepted>),
}

/// An answer, and what the protocol has apart: the text of the status and the body.
#[derive(Debug)]
pub(crate) struct Answered {
    pub response: Response,
    pub reason: String,
    pub apart: Option<Apart>,
    /// The page of the build that it is.
    pub still: Option<Rc<Page>>,
    /// Whether another server gave it.
    pub is_elsewhere: bool,
}

/// What the server answers to `request`, which came from `peer`.
pub(crate) async fn answer(mut request: Request, peer: IpAddr, shared: Rc<Shared>, asking: Asking) -> Answered {
    if let Err(status) = settle(&mut request) {
        let mut response = Response::problem(status);
        shared.options.security.protect(&mut response, asking.is_tls, Allowed::Nothing);
        return without_program(response);
    }
    if let Some((served, port)) = shared.options.redirects {
        return without_program(redirect::answer(&request, &served.site, port));
    }
    let mut client = shared.options.proxies.client(peer, &request);
    if asking.is_tls {
        // A proxy that the project trusts may have had another scheme at its other side.
        client.scheme = client.scheme.or(Some(HTTPS));
    }
    let is_tls = client.scheme == Some(HTTPS);
    let Options { assets, routing, security, health, inspectors, .. } = &shared.options;
    let own = match health.answer(&request, client.address, app::phase()) {
        Some(Told::Answer(answer)) => Some(answer),
        Some(Told::Profile(time)) => Some(health::profiled((inspectors.profile)(time).await)),
        Some(Told::Heap) => Some(health::counted((inspectors.heap)().await)),
        told => {
            if let Some(method) = told.and_then(|told| told.method()) {
                method.clone_into(&mut request.method);
            }
            (!app::is_ready()).then(health::starting)
        }
    };
    if let Some(mut response) = own {
        security.protect(&mut response, is_tls, Allowed::Nothing);
        return without_program(response);
    }
    // The end of the path of an asset is its own, and no rule of the project takes it.
    let of_assets = routing.without_base(&request.target).filter(|_| !health::is_own(&request.method));
    if let Some((mut response, file)) = of_assets.and_then(|path| assets.answer(path, &request)) {
        security.protect(&mut response, is_tls, Allowed::Nothing);
        return Answered { apart: file.map(Apart::File), ..without_program(response) };
    }
    let (mut answered, nonce) = made(request, &client, &shared, asking).await;
    if answered.is_elsewhere {
        security.protect_elsewhere(&mut answered.response, is_tls);
        return answered;
    }
    let allowed = match &answered.still {
        Some(page) => {
            Allowed::Sources { nonce: nonce.as_deref(), scripts: &page.info.scripts, styles: &page.info.styles }
        }
        None => nonce.as_deref().into(),
    };
    security.protect(&mut answered.response, is_tls, allowed);
    answered
}

/// The answer that the program gives with `reply`.
fn replied(reply: Reply, exchange: &Exchange) -> Answered {
    let (mut response, mut reason) = response(reply);
    let status = response.status;
    let mut still = None;
    let apart = marked(&mut response).and_then(|place| {
        if let Some(bytes) = exchange.kept::<RefCell<Vec<u8>>>(place) {
            response.body = bytes.take();
            return None;
        }
        if let Some(sending) = exchange.kept::<Sending>(place) {
            still = exchange.kept_of::<Shell>().map(|shell| Rc::clone(&shell.0));
            return Some(Apart::Stream(sending));
        }
        if let Some(accepted) = exchange.kept::<Accepted>(place) {
            return Some(Apart::Socket(accepted));
        }
        let (method, headers) = exchange.read(|received| (received.method.clone(), received.headers.clone()));
        if let Some(page) = exchange.kept::<Page>(place) {
            stills::write(&page, &mut response, (&method, &headers));
            still = Some(page);
            return None;
        }
        let opened = exchange.kept::<Opened>(place);
        select(&mut response, opened.as_deref(), (&method, &headers)).map(Apart::File)
    });
    if response.status != status {
        reason.clear();
    }
    Answered { response, reason, apart, still, is_elsewhere: false }
}

/// An answer that the program does not give.
pub(crate) fn without_program(response: Response) -> Answered {
    Answered { response, reason: String::new(), still: None, apart: None, is_elsewhere: false }
}

/// The answer to the request of `client`, and the nonce of its scripts.
async fn made(
    mut request: Request,
    client: &Client,
    shared: &Rc<Shared>,
    asking: Asking,
) -> (Answered, Option<String>) {
    let Shared { options, host, .. } = &**shared;
    if !health::is_own(&request.method) {
        match options.routing.apply(&mut request, client.host.as_deref()) {
            Found::Program => {}
            Found::Answer(found) => return (without_program(found), None),
            Found::Elsewhere(target) => {
                return (elsewhere::answer(&target, request, client, shared, asking).await, None);
            }
        }
    }
    if options.health.hides(&request.target, client.address) {
        return (without_program(Response::problem(FORBIDDEN)), None);
    }
    let accept = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(ACCEPT));
    let accept = accept.map(|(_, value)| value.clone()).filter(|_| options.shows_errors);
    let received = match received(request, client, host, asking.upload.is_some()) {
        Ok(received) => received,
        Err(status) => return (without_program(Response::problem(status)), None),
    };
    // What the log says of a request that fails, and the report of `SIGQUIT` of one under way: its query may have what is not for a log.
    let path = received.url.split(['?', '#']).next().unwrap_or_default();
    let under_way = requests::begin(&format!("{} {path}", received.method));
    let owner = Owner::request();
    let exchange = Rc::new(Exchange::new(received, owner));
    let Asking { running, since_ms, upload, exchange: place, .. } = asking;
    if let Some(upload) = upload {
        // It is the first thing that the request keeps: `upload::PLACE`.
        exchange.keep(upload);
    }
    if let Some(own) = &options.server {
        let own: Rc<Own> = Rc::clone(own);
        exchange.keep(own);
    }
    let _ = place.set(Rc::clone(&exchange));
    let program = Arena::run(TaskKind::Request, run(Rc::clone(&exchange), owner, Rc::clone(shared), since_ms));
    let ended = reply(&exchange, async move {
        let _running = running;
        program.await;
    });
    let ended = ended.await;
    if let Err(Failure { stack, .. }) = &ended
        && !stack.is_empty()
    {
        complain(&format!("error: {} failed: {stack}", under_way.name()));
    }
    (ended_with(ended, &exchange, options, accept.as_deref()), exchange.nonce())
}

/// The answer to a request that ended so, whose client takes the types `accept`.
fn ended_with(ended: Result<Reply, Failure>, exchange: &Exchange, options: &Options, accept: Option<&str>) -> Answered {
    let of_browser = |answer| match &options.dev {
        Some(dev) => dev.with_client(answer),
        None => answer,
    };
    match ended {
        Ok(reply) => {
            let mut answered = replied(reply, exchange);
            match (&answered.apart, &options.dev) {
                (None, _) => answered.response = of_browser(answered.response),
                (Some(Apart::Stream(sending)), Some(dev)) => {
                    if let Some(script) = dev.script(&mut answered.response.headers) {
                        sending.end_with(script);
                    }
                }
                (Some(_), _) => {}
            }
            answered
        }
        Err(failure) if options.shows_errors => {
            without_program(of_browser(error_page::answer(failure, accept.unwrap_or_default())))
        }
        Err(failure) => without_program(problem(failure)),
    }
}

/// The reply of the program that `running` runs, which goes on in a task of its own when it has more to do.
async fn reply(exchange: &Exchange, running: impl Future<Output = ()> + 'static) -> Result<Reply, Failure> {
    let (mut running, mut reply) = (Box::pin(running), pin!(exchange.reply()));
    let mut goes_on = true;
    let given = poll_fn(|context| {
        goes_on = goes_on && running.as_mut().poll(context).is_pending();
        reply.as_mut().poll(context)
    })
    .await;
    if goes_on {
        spawn(running);
    }
    given
}

/// Runs the program for a request until it has answered and its work has ended, or the time of the request has.
async fn run(exchange: Rc<Exchange>, owner: Owner, shared: Rc<Shared>, since_ms: Rc<Cell<u64>>) {
    let (given, handler) = (Rc::clone(&exchange), shared.options.handler);
    let started = turn(owner, move || {
        given.offer();
        handler();
    });
    if started.await.is_err() {
        return exchange.refuse(UNAVAILABLE);
    }
    exchange.answered().await;
    if !ends_in_time(&exchange, &shared, since_ms.get()).await {
        exchange.leave(Left::Time);
        exchange.told().await;
    }
    exchange.settle(async { _ = sleep_steady(GRACE).await }).await;
    exchange.close();
}

/// What waits for the time of a request.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    alarm: Alarm,
    rings_ms: u64,
}

impl Clock {
    /// Ready when `now_ms` reaches `late_ms`, which may change between two calls. Who changes one that is `u64::MAX`, which
    /// never comes, calls again.
    pub(crate) fn poll_late(
        &mut self,
        context: &mut Context<'_>,
        late_ms: impl Fn() -> u64,
        now_ms: impl Fn() -> u64,
    ) -> Poll<()> {
        loop {
            let (late, now) = (late_ms(), now_ms());
            if late <= now {
                return Poll::Ready(());
            }
            if late == u64::MAX {
                return Poll::Pending;
            }
            if late != self.rings_ms {
                self.alarm.set(Duration::from_millis(late - now));
                self.rings_ms = late;
            }
            if self.alarm.poll_rung(context).is_pending() {
                return Poll::Pending;
            }
            self.rings_ms = 0;
        }
    }
}

/// Whether the work of a request that is answered ends before its time does.
async fn ends_in_time(exchange: &Exchange, shared: &Shared, since_ms: u64) -> bool {
    let (mut over, mut clock) = (pin!(exchange.over()), Clock::default());
    poll_fn(|context| {
        if over.as_mut().poll(context).is_ready() {
            return Poll::Ready(true);
        }
        if exchange.is_streaming() {
            // The time is that of the answer, and the client has begun to get it.
            return Poll::Pending;
        }
        let limit_ms = || exchange.limit_ms().unwrap_or(shared.options.limits.request_ms);
        let late_ms = || since_ms.saturating_add(limit_ms());
        clock.poll_late(context, late_ms, || shared.now_ms()).map(|()| false)
    })
    .await
}
