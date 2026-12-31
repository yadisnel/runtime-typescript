//! The connections and the listeners that a program has, on the engine or on the sockets of the system.

#[cfg(target_os = "linux")]
mod core;
mod direct;
mod secured;
mod turns;
mod udp;

use std::future::ready;
use std::io;
use std::net::{Ipv6Addr, Shutdown, SocketAddr};
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;

pub(crate) use direct::at_once;
pub use direct::patiently;
pub(crate) use secured::Stream as Secured;
pub(crate) use udp::{Datagrams, interface_number};

/// An address of IPv6 and its zone, of a text that has both.
pub(crate) fn split_zone(text: &str) -> Option<(&str, &str)> {
    text.split_once('%').filter(|(address, zone)| address.parse::<Ipv6Addr>().is_ok() && !zone.is_empty())
}

/// The longest path of a socket with its last zero, `sun_path` of the system.
const LONGEST_PATH: usize = if cfg!(target_os = "linux") { 108 } else { 104 };

/// Refuses a path that the name of a socket cannot have: the engine would cut a long one, and Linux makes a name for an
/// empty one.
fn check_path(path: &Path) -> io::Result<()> {
    let bytes = path.as_os_str().as_encoded_bytes();
    if bytes.is_empty() || bytes.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if bytes.len() < LONGEST_PATH { Ok(()) } else { Err(io::ErrorKind::InvalidFilename.into()) }
}

/// Where a side of a connection is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Ip(SocketAddr),
    /// The path of a socket of the Unix domain, empty when it has no name.
    Unix(String),
}

impl Place {
    /// The address, the port and the family as the program has them. The family is 0 for a socket of the Unix domain. An
    /// IPv4 client of an IPv6 listener has its IPv4 address.
    pub(crate) fn parts(&self) -> (String, u16, i64) {
        match self {
            Self::Unix(path) => (path.clone(), 0, 0),
            Self::Ip(address) => {
                let ip = address.ip().to_canonical();
                let zone = match address {
                    SocketAddr::V6(v6) if v6.scope_id() != 0 => format!("%{}", v6.scope_id()),
                    _ => String::new(),
                };
                (format!("{ip}{zone}"), address.port(), if ip.is_ipv4() { 4 } else { 6 })
            }
        }
    }
}

/// Runs `$do` with the connection or the listener, whichever kind it is, or the arm of the other kinds.
macro_rules! either {
    ($it:expr, $one:ident => $do:expr $(, $other:pat => $with:expr)?) => {
        match $it {
            $($other => $with,)?
            Self::Direct($one) => $do,
            #[cfg(target_os = "linux")]
            Self::Core($one) => $do,
        }
    };
}

/// A connection.
#[derive(Clone)]
pub(crate) enum Stream {
    Direct(Rc<direct::Stream>),
    #[cfg(target_os = "linux")]
    Core(Rc<core::Stream>),
    /// One of the others, with TLS.
    Secured(Rc<secured::Stream>),
}

impl Stream {
    /// Connects to `to`, from the address `from` when it is given, and stops after `wait`.
    pub(crate) async fn connect(to: SocketAddr, from: Option<SocketAddr>, wait: Option<Duration>) -> io::Result<Self> {
        #[cfg(target_os = "linux")]
        if engine_is_ready() {
            // Whoever waits for the connection drops it after `wait`.
            return core::Stream::connect(to, from).await.map(Self::Core);
        }
        ready(direct::Stream::connect(to, from, wait)).await.map(|stream| Self::Direct(Rc::new(stream)))
    }

    pub(crate) async fn connect_unix(path: &Path) -> io::Result<Self> {
        check_path(path)?;
        #[cfg(target_os = "linux")]
        if engine_is_ready() {
            return core::Stream::connect_unix(path).await.map(Self::Core);
        }
        ready(direct::Stream::connect_unix(path)).await.map(|stream| Self::Direct(Rc::new(stream)))
    }

    /// The next bytes, none at the end.
    pub(crate) async fn read(&self) -> io::Result<Vec<u8>> {
        either!(self, stream => stream.read().await, Self::Secured(stream) => stream.read().await)
    }

    pub(crate) async fn write(&self, data: Vec<u8>) -> io::Result<()> {
        match self {
            Self::Direct(stream) => stream.write(&data).await,
            #[cfg(target_os = "linux")]
            Self::Core(stream) => stream.write(data).await,
            Self::Secured(stream) => stream.write(&data).await,
        }
    }

    /// Writes before what is asked for afterwards, and nobody waits for it nor for its error.
    fn write_alone(&self, data: &[u8]) {
        match self {
            Self::Direct(stream) => drop(stream.write(data)),
            #[cfg(target_os = "linux")]
            Self::Core(stream) => {
                let (stream, data) = (Rc::clone(stream), data.to_vec());
                rt_runtime::spawn(async move { drop(stream.write(data).await) });
            }
            Self::Secured(stream) => stream.write_alone(data),
        }
    }

    pub(crate) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        match self {
            Self::Direct(stream) => stream.shutdown(how),
            #[cfg(target_os = "linux")]
            Self::Core(stream) => {
                stream.shutdown(how);
                Ok(())
            }
            Self::Secured(stream) => stream.shutdown(how),
        }
    }

    /// Makes the writes in progress fail, and those that come. Without the engine a write ends when it is asked for.
    pub(crate) fn stop_writes(&self) {
        match self {
            Self::Direct(_) => {}
            #[cfg(target_os = "linux")]
            Self::Core(stream) => stream.stop_writes(),
            Self::Secured(stream) => stream.under().stop_writes(),
        }
    }

    pub(crate) async fn close(&self) -> io::Result<()> {
        either!(self, stream => stream.close().await, Self::Secured(stream) => stream.close().await)
    }

    pub(crate) fn set_nodelay(&self, on: bool) -> io::Result<()> {
        either!(self, stream => stream.set_nodelay(on), Self::Secured(stream) => stream.under().set_nodelay(on))
    }

    /// Asks the other side whether it lives after `idle` without a word from it, or never.
    pub(crate) fn set_keep_alive(&self, idle: Option<Duration>) -> io::Result<()> {
        match self {
            Self::Direct(_) => direct::set_keep_alive(idle),
            #[cfg(target_os = "linux")]
            Self::Core(stream) => stream.set_keep_alive(idle),
            Self::Secured(stream) => stream.under().set_keep_alive(idle),
        }
    }

    /// Where the two sides are, this one first.
    pub(crate) fn places(&self) -> io::Result<(Place, Place)> {
        either!(self, stream => stream.places(), Self::Secured(stream) => stream.under().places())
    }
}

/// How a listener of the engine takes connections. One without the engine has the queue of the system.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Listening {
    /// How many connections wait for `accept`; none for the default.
    #[cfg(target_os = "linux")]
    pub(crate) backlog: Option<u32>,
    /// Whether the kernel's hash spreads the connections over the cores, and not the CPU that gets them.
    #[cfg(target_os = "linux")]
    pub(crate) by_hash: bool,
}

impl Listening {
    pub(crate) fn new(backlog: Option<u32>, by_hash: bool) -> Self {
        #[cfg(not(target_os = "linux"))]
        let _ = (backlog, by_hash);
        Self {
            #[cfg(target_os = "linux")]
            backlog,
            #[cfg(target_os = "linux")]
            by_hash,
        }
    }
}

/// What takes connections.
#[derive(Clone)]
pub(crate) enum Listener {
    Direct(Rc<direct::Listener>),
    #[cfg(target_os = "linux")]
    Core(Rc<core::Listener>),
}

impl Listener {
    pub(crate) fn listen(address: SocketAddr, how: Listening) -> io::Result<Self> {
        #[cfg(target_os = "linux")]
        if engine_is_ready() {
            return core::Listener::listen(address, how).map(Self::Core);
        }
        direct::Listener::listen(address, how).map(|listener| Self::Direct(Rc::new(listener)))
    }

    pub(crate) fn listen_unix(path: &Path) -> io::Result<Self> {
        check_path(path)?;
        #[cfg(target_os = "linux")]
        if engine_is_ready() {
            return core::Listener::listen_unix(path).map(Self::Core);
        }
        direct::Listener::listen_unix(path).map(|listener| Self::Direct(Rc::new(listener)))
    }

    pub(crate) async fn accept(&self) -> io::Result<Stream> {
        match self {
            Self::Direct(listener) => listener.accept().await.map(|stream| Stream::Direct(Rc::new(stream))),
            #[cfg(target_os = "linux")]
            Self::Core(listener) => listener.accept().await.map(Stream::Core),
        }
    }

    pub(crate) fn place(&self) -> io::Result<Place> {
        either!(self, listener => listener.place())
    }

    /// Accepts no more. A socket of the Unix domain loses its file.
    pub(crate) fn close(&self) {
        either!(self, listener => listener.close());
    }
}
