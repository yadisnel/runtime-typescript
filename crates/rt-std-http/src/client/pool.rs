//! The connections of a client in a core: some of HTTP/1.1 for each server, each one for a request at a
//! time, or one of HTTP/2 for all.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rt_std_net::NetError;
use rt_std_net::link::{Every, Link, detach};
use rt_std_net::wait::{Gate, Waiters};

use super::{Request, Stats, h2};

/// The server of a connection.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    is_tls: bool,
    host: String,
    port: u16,
}

impl Place {
    pub(super) fn of(request: &Request) -> Self {
        Self { is_tls: request.is_tls, host: request.host.to_ascii_lowercase(), port: request.port }
    }
}

struct Idle {
    link: Link,
    since: Instant,
}

/// The connections with a server.
#[derive(Default)]
struct Server {
    /// The last one used goes first, so that the others get old.
    idle: RefCell<Vec<Idle>>,
    /// The connections of HTTP/1.1, also those in use.
    open: Cell<usize>,
    /// Whether the last connection was not of HTTP/2, so the next ones need not wait for each other.
    is_http1: Cell<bool>,
    http2: RefCell<Option<Rc<h2::Shared>>>,
    connecting: Gate,
    changes: Waiters,
}

/// A connection for a request.
pub(super) enum Taken {
    Http1(Lease),
    Http2(Rc<h2::Shared>),
}

/// A connection of HTTP/1.1 that one request uses. Dropping it closes the connection.
pub(super) struct Lease {
    link: Option<Link>,
    server: Rc<Server>,
    pool: Rc<Inner>,
}

impl fmt::Debug for Lease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Lease")
    }
}

struct Inner {
    most: usize,
    /// How long a connection waits.
    idle: Duration,
    servers: RefCell<BTreeMap<Place, Rc<Server>>>,
    requests: Cell<u64>,
    reused: Cell<u64>,
    sweeper: Cell<Option<Every>>,
}

/// The connections of a client.
pub(super) struct Pool(Rc<Inner>);

impl fmt::Debug for Pool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.stats().fmt(f)
    }
}

/// Room for one connection of HTTP/1.1, which is free again when nothing takes its place.
struct Room<'a>(Option<&'a Server>);

impl Room<'_> {
    /// A connection has the room now.
    fn fill(mut self) {
        self.0 = None;
    }
}

impl Drop for Room<'_> {
    fn drop(&mut self) {
        if let Some(server) = self.0 {
            server.open.set(server.open.get() - 1);
            server.changes.wake();
        }
    }
}

impl Server {
    fn is_unused(&self) -> bool {
        self.open.get() == 0 && self.http2.borrow().is_none()
    }

    fn shared(&self) -> Option<Rc<h2::Shared>> {
        let mut http2 = self.http2.borrow_mut();
        if http2.as_ref().is_some_and(|shared| !shared.is_open()) {
            // Its requests go on, and the last one closes it.
            *http2 = None;
        }
        http2.clone()
    }

    fn close_idle(&self, is_old: impl Fn(&Idle) -> bool) {
        let (old, kept): (Vec<Idle>, Vec<Idle>) = self.idle.take().into_iter().partition(is_old);
        self.idle.replace(kept);
        for idle in old {
            self.open.set(self.open.get() - 1);
            detach(async move { idle.link.close().await });
        }
        self.changes.wake();
    }
}

impl Inner {
    fn server(&self, place: &Place) -> Rc<Server> {
        Rc::clone(self.servers.borrow_mut().entry(place.clone()).or_default())
    }

    fn stats(&self) -> Stats {
        let servers = self.servers.borrow();
        let http2 = servers.values().filter_map(|server| server.shared());
        let (shared, unused) = http2.fold((0, 0), |(all, idle), one| (all + 1, idle + usize::from(one.is_idle())));
        Stats {
            open: servers.values().map(|server| server.open.get()).sum::<usize>() + shared,
            idle: servers.values().map(|server| server.idle.borrow().len()).sum::<usize>() + unused,
            requests: self.requests.get(),
            reused: self.reused.get(),
        }
    }

    /// Closes the connections that wait for too long.
    fn sweep(&self, wait: Duration) {
        let servers: Vec<Rc<Server>> = self.servers.borrow().values().map(Rc::clone).collect();
        for server in &servers {
            server.close_idle(|idle| idle.since.elapsed() >= wait);
            let mut http2 = server.http2.borrow_mut();
            if http2.as_ref().is_some_and(|shared| shared.is_idle_for(wait))
                && let Some(shared) = http2.take()
            {
                shared.close();
            }
        }
        drop(servers);
        // Whoever holds one of them may still use it.
        self.servers.borrow_mut().retain(|_, server| Rc::strong_count(server) > 1 || !server.is_unused());
    }

    /// Closes the old connections while there are some, also when no request comes.
    fn keep_sweeping(self: &Rc<Self>) {
        let sweeper = self.sweeper.take().unwrap_or_else(|| {
            let (pool, wait) = (Rc::downgrade(self), self.idle);
            Every::new(wait, move || {
                let Some(pool) = pool.upgrade() else { return false };
                pool.sweep(wait);
                let goes_on = !pool.servers.borrow().is_empty();
                if !goes_on {
                    pool.sweeper.take();
                }
                goes_on
            })
        });
        self.sweeper.set(Some(sweeper));
    }
}

impl Lease {
    pub(super) fn link(&self) -> Result<&Link, NetError> {
        self.link.as_ref().ok_or_else(|| super::broken("the connection has ended"))
    }

    /// Leaves the connection for another request.
    pub(super) async fn give_back(mut self) {
        // In a core this also begins the read that sees what comes while the connection waits.
        if let Some(link) = &self.link
            && link.has_unasked().await
        {
            return;
        }
        if let Some(link) = self.link.take() {
            self.server.idle.borrow_mut().push(Idle { link, since: Instant::now() });
            self.server.changes.wake();
            self.pool.keep_sweeping();
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(link) = self.link.take() {
            self.server.open.set(self.server.open.get() - 1);
            self.server.changes.wake();
            detach(async move { link.close().await });
        }
    }
}

impl Pool {
    pub(super) fn new(most: usize, idle: Duration) -> Self {
        Self(Rc::new(Inner {
            most,
            idle,
            servers: RefCell::default(),
            requests: Cell::default(),
            reused: Cell::default(),
            sweeper: Cell::default(),
        }))
    }

    pub(super) fn stats(&self) -> Stats {
        self.0.stats()
    }

    pub(super) fn close(&self) {
        self.0.sweep(Duration::ZERO);
    }

    /// A connection with a server, and whether another request had used it. `connect` makes a new one.
    pub(super) async fn take<F>(&self, place: &Place, connect: impl Fn() -> F) -> Result<(Taken, bool), NetError>
    where
        F: Future<Output = Result<(Link, bool), NetError>>,
    {
        let pool = &self.0;
        pool.requests.set(pool.requests.get() + 1);
        let server = pool.server(place);
        // Until the protocol is known, one request connects and the others wait for what it finds.
        let mut pass = None;
        loop {
            if let Some(taken) = self.ready(&server).await {
                pool.reused.set(pool.reused.get() + 1);
                return Ok((taken, true));
            }
            if server.is_http1.get() || !place.is_tls || pass.is_some() {
                break;
            }
            pass = Some(server.connecting.enter().await);
        }
        let room = server.changes.until(|| self.room(&server)).await;
        // A connection may have been left while this request waited for room.
        if let Some(taken) = self.ready(&server).await {
            pool.reused.set(pool.reused.get() + 1);
            return Ok((taken, true));
        }
        let (link, is_http2) = connect().await?;
        server.is_http1.set(!is_http2);
        if is_http2 {
            let shared = h2::Shared::new(link);
            server.http2.replace(Some(Rc::clone(&shared)));
            pool.keep_sweeping();
            return Ok((Taken::Http2(shared), false));
        }
        room.fill();
        Ok((Taken::Http1(Lease { link: Some(link), server: Rc::clone(&server), pool: Rc::clone(pool) }), false))
    }

    /// Room for a connection, or for one that somebody left.
    fn room<'a>(&self, server: &'a Server) -> Option<Room<'a>> {
        let has_room = server.open.get() < self.0.most || !server.idle.borrow().is_empty();
        has_room.then(|| {
            server.open.set(server.open.get() + 1);
            Room(Some(server))
        })
    }

    /// A connection that is there.
    async fn ready(&self, server: &Rc<Server>) -> Option<Taken> {
        if let Some(shared) = server.shared() {
            shared.catch_up().await;
            shared.wait_for_room().await;
            if shared.is_open() {
                return Some(Taken::Http2(shared));
            }
        }
        server.close_idle(|idle| idle.since.elapsed() >= self.0.idle);
        loop {
            let link = server.idle.borrow_mut().pop()?.link;
            // What came while no request waited is the answer to none (RFC 9112, section 9.2), or the end of the
            // connection.
            let has_ended = link.glance().await.is_some();
            let lease = Lease { link: Some(link), server: Rc::clone(server), pool: Rc::clone(&self.0) };
            if !has_ended {
                return Some(Taken::Http1(lease));
            }
        }
    }
}
