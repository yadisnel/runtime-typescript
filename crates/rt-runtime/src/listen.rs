//! Listeners: every core that calls [`listen`] gets its own socket on the address, with
//! `SO_REUSEADDR` and `SO_REUSEPORT`, so the kernel spreads connections over the cores and a connection stays on the
//! core that accepted it. An accepted socket has `TCP_NODELAY`, and a listener on `[::]` also takes IPv4 clients.
//!
//! With [`Steer::Cpu`] the last core to listen attaches the program of [`crate::steer`] to the group. The
//! program returns a position in the group, and the kernel numbers sockets in the order they join it, so the cores join
//! in order: core `k` waits until cores `0` to `k - 1` have. When that order cannot be kept (a core does not listen
//! within a second), pinning is off, or the kernel refuses the program, the kernel's hash spreads the connections and
//! the runtime says so once.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::sync::{Condvar, Mutex, Once};
use std::time::{Duration, Instant};

use rt_engine::engine::core::future::{ExceptionPtr, SystemError};
use rt_engine::engine::core::iostream::{InputStream, OutputStream, OutputStreamOptions};
use rt_engine::engine::core::reactor::{connect, listen_from_fd, listen_with};
use rt_engine::engine::core::sstring::Sstring;
use rt_engine::engine::net::api::{ConnectedSocket, ConnectedSocketInputStreamConfig, ServerSocket};
use rt_engine::engine::net::inet_address::InetAddress;
use rt_engine::engine::net::socket_defs::ECONNABORTED;
use rt_engine::engine::net::socket_defs::SocketAddress;
use rt_engine::engine::net::unix_address::UnixDomainAddr;

use crate::handover::Entry;
use crate::inherit;
use crate::run::{LOG, core_cpus};
use crate::steer::cpu_program;
use crate::{ListenOptions, Steer, core_count, core_id};
use rt_engine::log_info;

/// How long a core waits for the cores before it to join the group of an address.
const JOIN_WAIT: Duration = Duration::from_secs(1);

/// A reuseport group being formed: the next core to join and whether the cores joined in order so far.
#[derive(Clone, Copy)]
struct Group {
    next: u32,
    ordered: bool,
}

/// The groups by address, and the condition the cores wait on for their turn.
static GROUPS: Mutex<Option<HashMap<SocketAddr, Group>>> = Mutex::new(None);
static TURN: Condvar = Condvar::new();

/// Waits, up to [`JOIN_WAIT`], until the cores before `core` have joined the group of `address`; whether they did.
fn wait_for_turn(address: SocketAddr, core: u32) -> bool {
    let deadline = Instant::now() + JOIN_WAIT;
    let mut groups = GROUPS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    loop {
        let group = *groups.get_or_insert_with(HashMap::new).entry(address).or_insert(Group { next: 0, ordered: true });
        if group.next == core {
            return group.ordered;
        }
        let now = Instant::now();
        if group.next > core || now >= deadline {
            return false;
        }
        groups = TURN.wait_timeout(groups, deadline - now).unwrap_or_else(std::sync::PoisonError::into_inner).0;
    }
}

/// Records that `core` joined the group of `address`, in order or not, and wakes the cores waiting for their turn;
/// whether every core so far joined in order.
fn joined(address: SocketAddr, core: u32, in_order: bool) -> bool {
    let mut groups = GROUPS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let group = groups.get_or_insert_with(HashMap::new).entry(address).or_insert(Group { next: 0, ordered: true });
    group.ordered &= in_order;
    group.next = group.next.max(core + 1);
    let ordered = group.ordered;
    TURN.notify_all();
    ordered
}

/// Says once that steering by CPU is off, and why.
fn steering_off(reason: &str) {
    static SAID: Once = Once::new();
    SAID.call_once(|| log_info!(LOG, "connections are spread by the kernel's hash: {}", reason));
}

/// Attaches the steering program when the last core of an ordered group has joined.
fn steer_by_cpu(socket: &ServerSocket, ordered: bool) {
    let cpus: Option<Vec<u32>> = core_cpus().iter().copied().collect();
    let Some(cpus) = cpus.filter(|c| !c.is_empty()) else {
        steering_off("the cores are not pinned to CPUs");
        return;
    };
    if !ordered {
        steering_off("the cores did not open their sockets in order");
        return;
    }
    let program: Vec<(u16, u8, u8, u32)> = cpu_program(&cpus).iter().map(|i| (i.code, i.jt, i.jf, i.k)).collect();
    if let Err(e) = socket.attach_reuseport_cbpf(&program) {
        steering_off(&format!("the kernel refuses the program ({e:?})"));
    }
}

/// The size of the buffer of an accepted socket's output stream.
const OUTPUT_BUFFER: usize = 8192;

/// The I/O error of an engine error: the `errno` of a system error, the text of any other.
pub(crate) fn io_error(error: &ExceptionPtr) -> io::Error {
    match error.downcast_ref::<SystemError>() {
        Some(system) => io::Error::from_raw_os_error(system.code()),
        None => io::Error::other(format!("{error:?}")),
    }
}

/// The engine's form of `address`.
fn engine_address(address: SocketAddr) -> io::Result<SocketAddress> {
    let ip = InetAddress::from_sstring(&Sstring::from(address.ip().to_string().as_str())).map_err(|e| io_error(&e))?;
    Ok(SocketAddress::from_inet_address(&ip, address.port()))
}

/// The standard form of an engine address, built from the address bytes (an IPv4 client of a dual-stack listener
/// arrives as an IPv4-mapped IPv6 address, which comes back as IPv4).
fn std_address(address: &SocketAddress) -> io::Result<SocketAddr> {
    let inet = address.addr();
    let bytes = inet.data_bytes();
    let ip = match bytes.len() {
        4 => IpAddr::from(<[u8; 4]>::try_from(bytes).map_err(io::Error::other)?),
        16 => {
            let v6 = std::net::Ipv6Addr::from(<[u8; 16]>::try_from(bytes).map_err(io::Error::other)?);
            v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4)
        }
        n => return Err(io::Error::other(format!("an address of {n} bytes"))),
    };
    Ok(SocketAddr::new(ip, address.port()))
}

/// The listening socket of core `core` for listener `name`: the descriptor it inherited, if any, or a new socket.
fn open_or_take(
    name: &str,
    address: SocketAddr,
    core: u32,
    engine_options: rt_engine::engine::net::api::ListenOptions,
) -> io::Result<ServerSocket> {
    match inherit::take(name, core) {
        Some((inherited_on, _)) if inherited_on != address => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("the listener `{name}` was handed over on {inherited_on}, and the program listens on {address}"),
        )),
        Some((_, fd)) => listen_from_fd(fd, engine_address(address)?).map_err(|e| io_error(&e)),
        None => listen_with(engine_address(address)?, engine_options).map_err(|e| io_error(&e)),
    }
}

/// Opens the listening socket of the current core on `address`, or takes the one it inherited for the listener's
/// name (a handover or socket activation).
///
/// # Errors
///
/// The system error of creating, binding or listening on the socket, or an address the engine cannot take.
pub fn listen(address: SocketAddr, options: ListenOptions) -> io::Result<Listener> {
    crate::run::tell_backend();
    let ListenOptions { backlog, steer, name } = options;
    let engine_options = rt_engine::engine::net::api::ListenOptions {
        reuse_address: true,
        listen_backlog: i32::try_from(backlog).unwrap_or(i32::MAX),
        dual_stack: true,
        reuseport: true,
        ..Default::default()
    };
    let core = core_id().0;
    let name = name.unwrap_or_else(|| address.to_string());
    let in_order = wait_for_turn(address, core);
    let listened = open_or_take(&name, address, core, engine_options);
    let ordered = joined(address, core, in_order);
    let last = core + 1 == core_count();
    if last {
        inherit::close_rest(&name);
    }
    let socket = listened?;
    if address.port() == 0 {
        // The cores that listen where the system says join the group of that address.
        joined(std_address(&socket.local_address().map_err(|e| io_error(&e))?)?, core, core == 0);
    }
    let entry = socket.listening_fd().map(|fd| inherit::register(Entry { name, address }, fd)).transpose()?;
    if steer == Steer::Cpu && last {
        steer_by_cpu(&socket, ordered);
    }
    let state = Rc::new(ListenerState { socket: RefCell::new(socket), stopped: Cell::new(false), entry });
    LISTENERS.with(|l| l.borrow_mut().push(Rc::downgrade(&state)));
    Ok(Listener { state })
}

/// The state of one core's listener.
struct ListenerState {
    socket: RefCell<ServerSocket>,
    stopped: Cell<bool>,
    /// Its number among those for a successor.
    entry: Option<u64>,
}

impl Drop for ListenerState {
    /// Takes its duplicate away from those for a successor: with it the socket would go on in the kernel, which would give
    /// it connections that nobody accepts.
    fn drop(&mut self) {
        if let Some(entry) = self.entry {
            inherit::forget(entry);
        }
    }
}

/// The listening socket of one core.
pub struct Listener {
    state: Rc<ListenerState>,
}

thread_local! {
    /// The listeners this core opened, which a handover stops.
    static LISTENERS: RefCell<Vec<Weak<ListenerState>>> = const { RefCell::new(Vec::new()) };
}

/// Stops accepting on the listeners of this core, without touching their sockets, which a successor now shares: a
/// pending `accept` wakes and fails (or delivers a connection the kernel had already accepted), and every later one
/// fails at once.
pub(crate) fn stop_accepting_on_this_core() {
    let listeners = LISTENERS.with(|l| std::mem::take(&mut *l.borrow_mut()));
    for state in listeners.iter().filter_map(Weak::upgrade) {
        state.stopped.set(true);
        state.socket.borrow_mut().stop_accepting_locally();
    }
}

/// Stops accepting on every core (after a successor took the listeners) and waits until all of them have, up to `limit`;
/// callable from any thread that is not of a core.
pub(crate) fn stop_accepting_everywhere(limit: Duration) {
    let (sender, cores) = std::sync::mpsc::channel();
    rt_engine::engine::core::alien::run_on_every_shard(move || {
        stop_accepting_on_this_core();
        let _ = sender.send(());
    });
    let end = Instant::now() + limit;
    // The channel closes with the last core.
    while cores.recv_timeout(end.saturating_duration_since(Instant::now())).is_ok() {}
}

impl Listener {
    /// The address that the system gave to the socket.
    ///
    /// # Errors
    ///
    /// The system error of `getsockname`.
    pub fn local_address(&self) -> io::Result<SocketAddr> {
        std_address(&self.state.socket.borrow().local_address().map_err(|e| io_error(&e))?)
    }

    /// Accepts no more: a pending `accept` fails with `ECONNABORTED`, and so does every later one.
    pub fn close(&self) {
        self.state.stopped.set(true);
        if let Some(entry) = self.state.entry {
            inherit::forget(entry);
        }
        self.state.socket.borrow_mut().abort_accept();
    }

    /// Accepts the next connection of this core, with `TCP_NODELAY` on.
    ///
    /// # Errors
    ///
    /// The system error of accepting or of setting `TCP_NODELAY`.
    pub async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
        if self.state.stopped.get() {
            return Err(io::Error::from_raw_os_error(ECONNABORTED));
        }
        let accepting = self.state.socket.borrow_mut().accept();
        let accepted = accepting.await.map_err(|e| io_error(&e))?;
        let mut connection = accepted.connection;
        connection.set_nodelay(true).map_err(|e| io_error(&e))?;
        let peer = std_address(&accepted.remote_address)?;
        Ok((TcpStream::over(connection), peer))
    }
}

/// An accepted TCP connection, served by the core that accepted it.
pub struct TcpStream {
    /// A [`Stopper`] holds it too.
    socket: Rc<RefCell<ConnectedSocket>>,
    input: InputStream<u8>,
    output: OutputStream<u8>,
}

/// Connects to the Unix socket at `path`, from the current core.
///
/// # Errors
///
/// The system error of the connection.
pub async fn connect_unix(path: &Path) -> io::Result<TcpStream> {
    let address = SocketAddress::from_unix_domain_addr(&UnixDomainAddr::new(path.as_os_str().as_bytes()));
    connect(address).await.map(TcpStream::over).map_err(|e| io_error(&e))
}

impl TcpStream {
    /// The connection of a socket of the engine, as one that this core made.
    #[must_use]
    pub fn over(mut socket: ConnectedSocket) -> TcpStream {
        let input = socket.input(ConnectedSocketInputStreamConfig::default());
        // Without batched flushes, so that `write_all` returns once its bytes reached the socket, before whatever
        // the program sends next (`sendfile` included).
        let output = socket
            .output_with(OUTPUT_BUFFER, OutputStreamOptions { batch_flushes: false, ..OutputStreamOptions::default() });
        TcpStream { socket: Rc::new(RefCell::new(socket)), input, output }
    }

    /// The next bytes the peer sent; empty once the peer closed its side.
    ///
    /// # Errors
    ///
    /// The system error of the read.
    pub async fn read(&mut self) -> io::Result<Vec<u8>> {
        Reader(&mut self.input).read().await
    }

    /// The socket and its two directions, for a program that uses each one on its own. The output has to be closed before it
    /// is dropped.
    #[must_use]
    pub fn into_parts(self) -> (Rc<RefCell<ConnectedSocket>>, InputStream<u8>, OutputStream<u8>) {
        (self.socket, self.input, self.output)
    }

    /// The two directions of the connection, which may be used at the same time, and what stops them.
    pub fn split(&mut self) -> (Reader<'_>, Writer<'_>, Stopper) {
        (Reader(&mut self.input), Writer(&mut self.output, &self.socket), Stopper(Rc::clone(&self.socket)))
    }

    /// Writes all of `bytes` and flushes them.
    ///
    /// # Errors
    ///
    /// The system error of the write.
    pub async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        Writer(&mut self.output, &self.socket).write_all(bytes).await
    }

    /// Whether `TCP_NODELAY` is on.
    ///
    /// # Errors
    ///
    /// The system error of `getsockopt`.
    pub fn nodelay(&self) -> io::Result<bool> {
        self.socket.borrow().get_nodelay().map_err(|e| io_error(&e))
    }

    /// Sends `len` bytes of `file` from `offset` after the bytes already written; see
    /// [`sendfile`](crate::sendfile).
    pub(crate) async fn send_file(&mut self, file: &std::fs::File, offset: u64, len: u64) -> io::Result<u64> {
        Writer(&mut self.output, &self.socket).send_file(file, offset, len).await
    }

    /// Closes the connection: flushes and closes the output, then the input.
    ///
    /// # Errors
    ///
    /// The system error of the flush or the close.
    pub async fn close(&mut self) -> io::Result<()> {
        self.output.close().await.map_err(|e| io_error(&e))?;
        self.input.close().await.map_err(|e| io_error(&e))
    }
}

/// What a connection receives.
pub struct Reader<'a>(&'a mut InputStream<u8>);

impl Reader<'_> {
    /// The next bytes the peer sent; empty once the peer closed its side or [`Stopper::stop_reading`] did.
    ///
    /// # Errors
    ///
    /// The system error of the read.
    pub async fn read(&mut self) -> io::Result<Vec<u8>> {
        let buffer = self.0.read().await.map_err(|e| io_error(&e))?;
        Ok(buffer.as_slice().to_vec())
    }
}

/// What a connection sends.
pub struct Writer<'a>(&'a mut OutputStream<u8>, &'a RefCell<ConnectedSocket>);

impl Writer<'_> {
    /// Writes all of `bytes` and flushes them.
    ///
    /// # Errors
    ///
    /// The system error of the write.
    pub async fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.0.write(bytes).await.map_err(|e| io_error(&e))?;
        self.0.flush().await.map_err(|e| io_error(&e))
    }

    /// Sends `len` bytes of `file` from `offset` after the bytes already written, with `sendfile(2)`, and gives how many
    /// went: fewer when the file ends first.
    ///
    /// # Errors
    ///
    /// The error of the socket or of the file.
    pub async fn send_file(&mut self, file: &std::fs::File, offset: u64, len: u64) -> io::Result<u64> {
        use std::os::fd::AsRawFd as _;
        self.0.flush().await.map_err(|e| io_error(&e))?;
        let sending = self.1.borrow_mut().sendfile(file.as_raw_fd(), offset, len);
        sending.await.map_err(|e| io_error(&e))
    }
}

/// Ends the directions of a connection from outside a read or a write that waits.
pub struct Stopper(Rc<RefCell<ConnectedSocket>>);

impl Stopper {
    /// Reads no more: the read that waits and the ones after it give nothing or fail.
    pub fn stop_reading(&self) {
        self.0.borrow_mut().shutdown_input();
    }

    /// How many bytes the peer has acknowledged since the connection began; none when the system does not say.
    #[must_use]
    pub fn acknowledged_bytes(&self) -> Option<u64> {
        self.0.borrow().acknowledged_bytes()
    }

    /// Writes no more: the write that waits and the ones after it fail.
    pub fn stop_writing(&self) {
        self.0.borrow_mut().shutdown_output();
    }
}
