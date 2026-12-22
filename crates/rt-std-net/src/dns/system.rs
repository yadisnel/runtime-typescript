//! The resolver of a core with the files and the network of the machine.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use rt_engine::engine::core::coroutine::make_coroutine;
use rt_engine::engine::core::future::{ExceptionPtr, SystemError};
use rt_engine::engine::core::reactor::make_unbound_datagram_channel;
use rt_engine::engine::core::sstring::Sstring;
use rt_engine::engine::core::temporary_buffer::TemporaryBuffer;
use rt_engine::engine::core::timer::{SteadyClockType, Timer};
use rt_engine::engine::net::api::DatagramChannel;
use rt_engine::engine::net::inet_address::InetAddress;
use rt_engine::engine::net::packet::Packet;
use rt_engine::engine::net::socket_defs::Ipv6Addr;
use rt_engine::engine::net::socket_defs::SocketAddress;
use rt_runtime::spawn_blocking;

use crate::dns::config::{Config, Hosts};
use crate::dns::message::answers;
use crate::dns::{Resolver, Transport, ask_by_tcp};

const RESOLV_CONF: &str = "/etc/resolv.conf";
const HOSTS: &str = "/etc/hosts";
/// How often the files are looked at for a change.
const LOOK: Duration = Duration::from_secs(5);

/// The sockets of the engine.
#[derive(Clone, Copy, Debug, Default)]
pub struct Network;

impl Transport for Network {
    async fn udp(&self, server: SocketAddr, query: &[u8], wait: Duration) -> io::Result<Vec<u8>> {
        let query = query.to_vec();
        // The engine needs the socket until its read ends, so the exchange goes on by itself when nobody waits for it.
        let exchange = make_coroutine(async move { Ok(exchange(server, &query, wait).await) });
        exchange.await.map_err(|e| system_error(&e))?
    }

    async fn tcp(&self, server: SocketAddr, query: &[u8], wait: Duration) -> io::Result<Vec<u8>> {
        let query = query.to_vec();
        spawn_blocking(move || ask_by_tcp(server, &query, wait)).await.map_err(io::Error::other)?
    }
}

async fn exchange(server: SocketAddr, query: &[u8], wait: Duration) -> io::Result<Vec<u8>> {
    let place = engine_address(server)?;
    let channel = make_unbound_datagram_channel(place.family()).map_err(|e| system_error(&e))?;
    let channel = Rc::new(RefCell::new(channel));
    let late = Rc::new(Cell::new(false));
    let (ends, is_late) = (Rc::clone(&channel), Rc::clone(&late));
    let mut limit = Box::pin(Timer::<SteadyClockType>::with_callback(move || {
        is_late.set(true);
        // The read in progress ends with an error.
        ends.borrow_mut().shutdown_input();
    }));
    limit.as_mut().arm_in(wait);
    let answer = ask(&channel, &place, query).await;
    drop(limit);
    channel.borrow_mut().close();
    if late.get() && answer.is_err() { Err(io::ErrorKind::TimedOut.into()) } else { answer }
}

async fn ask(channel: &RefCell<DatagramChannel>, server: &SocketAddress, query: &[u8]) -> io::Result<Vec<u8>> {
    let sent = channel.borrow_mut().send(server, Packet::from_data(query));
    sent.await.map_err(|e| system_error(&e))?;
    loop {
        let received = channel.borrow_mut().receive();
        let mut datagram = received.await.map_err(|e| system_error(&e))?;
        let source = datagram.get_src();
        let parts = datagram.get_data().release();
        let message: Vec<u8> = parts.iter().flat_map(TemporaryBuffer::as_slice).copied().collect();
        if source.addr() == server.addr() && source.port() == server.port() && answers(&message, query) {
            return Ok(message);
        }
    }
}

fn system_error(error: &ExceptionPtr) -> io::Error {
    let known = error.downcast_ref::<SystemError>().map(|e| io::Error::from_raw_os_error(e.code()));
    known.unwrap_or_else(|| io::Error::other(format!("{error:?}")))
}

fn engine_address(address: SocketAddr) -> io::Result<SocketAddress> {
    let text = Sstring::from(address.ip().to_string().as_str());
    let ip = InetAddress::from_sstring(&text).map_err(|e| system_error(&e))?;
    Ok(match address {
        SocketAddr::V6(v6) if v6.scope_id() != 0 => {
            SocketAddress::from_ipv6_addr_scope(&Ipv6Addr::from_inet_address(&ip, address.port()), v6.scope_id())
        }
        _ => SocketAddress::from_inet_address(&ip, address.port()),
    })
}

/// When the two files changed.
type Stamp = [Option<SystemTime>; 2];

fn stamp() -> Stamp {
    [RESOLV_CONF, HOSTS].map(|path| fs::metadata(path).and_then(|info| info.modified()).ok())
}

/// A file that is not there, or cannot be read, counts as an empty one.
fn load() -> (Stamp, Config, Hosts) {
    let stamp = stamp();
    let [config, hosts] = [RESOLV_CONF, HOSTS]
        .map(|path| fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default());
    let scope = |zone: &str| {
        let known = !zone.contains('/');
        known.then(|| fs::read_to_string(format!("/sys/class/net/{zone}/ifindex")).ok()?.trim().parse().ok()).flatten()
    };
    (stamp, Config::parse(&config, scope), Hosts::parse(&hosts))
}

/// The resolver of a core. It takes the changes of `/etc/resolv.conf` and `/etc/hosts` within five seconds.
#[derive(Debug)]
pub struct SystemResolver {
    resolver: Resolver<Network>,
    stamp: Cell<Stamp>,
    looked: Cell<Instant>,
}

impl SystemResolver {
    /// The resolver with the files as they are now.
    ///
    /// # Errors
    ///
    /// That of the blocking pool, which reads them.
    pub async fn open() -> io::Result<Self> {
        let (stamp, config, hosts) = spawn_blocking(load).await.map_err(io::Error::other)?;
        let resolver = Resolver::new(Network, config, hosts);
        Ok(SystemResolver { resolver, stamp: Cell::new(stamp), looked: Cell::new(Instant::now()) })
    }

    /// The resolver, for one query.
    pub async fn get(&self) -> &Resolver<Network> {
        if self.looked.get().elapsed() >= LOOK {
            self.looked.set(Instant::now());
            let known = self.stamp.get();
            // When the pool has no room, the files that were read last still count.
            if let Ok(Some((stamp, config, hosts))) = spawn_blocking(move || (stamp() != known).then(load)).await {
                self.resolver.configure(config, hosts);
                self.stamp.set(stamp);
            }
        }
        &self.resolver
    }

    /// The addresses of `host`, itself when it is an address.
    ///
    /// # Errors
    ///
    /// Those of [`Resolver::lookup`].
    pub async fn lookup(&self, host: &str) -> Result<Vec<IpAddr>, crate::dns::Error> {
        self.get().await.lookup(host, None).await
    }
}
