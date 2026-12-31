//! The connections of a core, over the sockets of the engine.
//!
//! The engine needs a stream until the operation on it ends. So each operation is a coroutine of the engine that holds the
//! connection, and goes on when the call that asked for it is cancelled.

use std::cell::{Cell, RefCell};
use std::io;
use std::net::{Shutdown, SocketAddr};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use rt_engine::engine::core::coroutine::make_coroutine;
use rt_engine::engine::core::future::ExceptionPtr;
use rt_engine::engine::core::iostream::{InputStream, OutputStream};
use rt_engine::engine::core::reactor::{listen_with, make_socket};
use rt_engine::engine::net::api::{
    ConnectedSocket, KeepaliveParams, ListenOptions, ServerSocket, Socket, TcpKeepaliveParams, Transport,
};
use rt_engine::engine::net::socket_defs::SocketAddress;
use rt_engine::engine::net::unix_address::UnixDomainAddr;
use rt_runtime::TcpStream;

use super::turns::Turns;
use super::{Listening, Place};
use crate::address::{engine_address, io_error, place_of};

/// How often a silent connection is asked again whether it lives, and how many times, as in Node.
const PROBE_INTERVAL: Duration = Duration::from_secs(1);
const PROBES: u32 = 10;

/// Runs `operation` until its end, also when nobody waits for it any more.
pub(crate) async fn detached<T: 'static>(operation: impl Future<Output = T> + 'static) -> io::Result<T> {
    make_coroutine::<T, _>(async move { Ok::<T, ExceptionPtr>(operation.await) }).await.map_err(|e| io_error(&e))
}

pub(crate) struct Stream {
    socket: Rc<RefCell<ConnectedSocket>>,
    /// Neither is here while an operation uses it, nor after the end of the connection.
    input: Cell<Option<InputStream<u8>>>,
    output: Cell<Option<OutputStream<u8>>>,
    reads: Turns,
    writes: Turns,
    /// What was read and nobody took yet.
    ready: Cell<Option<io::Result<Vec<u8>>>>,
    /// Whether there is nothing more to read.
    has_ended: Cell<bool>,
    is_closed: Cell<bool>,
}

impl Stream {
    fn new(stream: TcpStream) -> Rc<Self> {
        let (socket, input, output) = stream.into_parts();
        Rc::new(Self {
            socket,
            input: Cell::new(Some(input)),
            output: Cell::new(Some(output)),
            reads: Turns::default(),
            writes: Turns::default(),
            ready: Cell::default(),
            has_ended: Cell::default(),
            is_closed: Cell::default(),
        })
    }

    /// Connects to `to`, from `from` when it is given. The attempt ends when nobody waits for it.
    pub(crate) async fn connect(to: SocketAddr, from: Option<SocketAddr>) -> io::Result<Rc<Self>> {
        let from = from.map(engine_address).transpose()?.unwrap_or_default();
        let connected = connect(engine_address(to)?, from).await?;
        let stream = Self::new(TcpStream::over(connected));
        stream.set_nodelay(true)?;
        Ok(stream)
    }

    pub(crate) async fn connect_unix(path: &Path) -> io::Result<Rc<Self>> {
        let connected = connect(unix_address(path), SocketAddress::default()).await?;
        Ok(Self::new(TcpStream::over(connected)))
    }

    /// The next bytes, none at the end.
    pub(crate) async fn read(self: &Rc<Self>) -> io::Result<Vec<u8>> {
        loop {
            if let Some(ready) = self.ready.take() {
                return ready;
            }
            if self.has_ended.get() {
                return Ok(Vec::new());
            }
            let stream = Rc::clone(self);
            detached(async move { stream.fill().await }).await?;
        }
    }

    /// Reads once, unless what was read before still waits for somebody.
    async fn fill(&self) {
        let _turn = self.reads.next().await;
        let ready = self.ready.take();
        if ready.is_some() || self.has_ended.get() {
            self.ready.set(ready);
            return;
        }
        let Some(mut input) = self.input.take() else { return self.has_ended.set(true) };
        let reading = input.read();
        let read = reading.await.map(|data| data.as_slice().to_vec()).map_err(|e| io_error(&e));
        self.input.set(Some(input));
        // A read that `shutdown` stopped is the end and no error.
        let read = if self.has_ended.get() { Ok(Vec::new()) } else { read };
        self.has_ended.set(!matches!(&read, Ok(data) if !data.is_empty()));
        self.ready.set(Some(read));
    }

    pub(crate) async fn write(self: &Rc<Self>, data: Vec<u8>) -> io::Result<()> {
        let stream = Rc::clone(self);
        detached(async move {
            let _turn = stream.writes.next().await;
            let mut output = stream.output.take().ok_or(io::ErrorKind::NotConnected)?;
            let written = write_all(&mut output, &data).await;
            stream.output.set(Some(output));
            written.map_err(|e| io_error(&e))
        })
        .await?
    }

    fn stop_reading(&self) {
        self.has_ended.set(true);
        self.socket.borrow_mut().shutdown_input();
    }

    /// Ends one direction or both. The writes in progress end before.
    pub(crate) fn shutdown(self: &Rc<Self>, how: Shutdown) {
        if how != Shutdown::Write {
            self.stop_reading();
        }
        if how != Shutdown::Read {
            let stream = Rc::clone(self);
            rt_runtime::spawn(async move {
                let _turn = stream.writes.next().await;
                stream.socket.borrow_mut().shutdown_output();
            });
        }
    }

    /// Makes the writes in progress fail, as those that wait for a client that reads nothing.
    pub(crate) fn stop_writes(&self) {
        self.socket.borrow_mut().shutdown_output();
    }

    /// Closes the connection when the writes in progress end.
    pub(crate) async fn close(self: &Rc<Self>) -> io::Result<()> {
        if self.is_closed.replace(true) {
            return Ok(());
        }
        self.stop_reading();
        let stream = Rc::clone(self);
        detached(async move {
            let _writes = stream.writes.next().await;
            let closed = match stream.output.take() {
                Some(mut output) => output.close().await,
                None => Ok(()),
            };
            let _reads = stream.reads.next().await;
            if let Some(mut input) = stream.input.take() {
                // Nothing reads any more, so its error says nothing.
                let _ = input.close().await;
            }
            closed.map_err(|e| io_error(&e))
        })
        .await?
    }

    pub(crate) fn set_nodelay(&self, on: bool) -> io::Result<()> {
        self.socket.borrow_mut().set_nodelay(on).map_err(|e| io_error(&e))
    }

    pub(crate) fn set_keep_alive(&self, idle: Option<Duration>) -> io::Result<()> {
        let mut socket = self.socket.borrow_mut();
        socket.set_keepalive(idle.is_some()).map_err(|e| io_error(&e))?;
        let Some(idle) = idle else { return Ok(()) };
        // The system counts whole seconds, one at least.
        let idle = Duration::from_secs((idle.as_secs() + u64::from(idle.subsec_nanos() > 0)).max(1));
        let parameters = KeepaliveParams::Tcp(TcpKeepaliveParams { idle, interval: PROBE_INTERVAL, count: PROBES });
        socket.set_keepalive_parameters(&parameters).map_err(|e| io_error(&e))
    }

    /// The addresses of the two sides, the one of this side first.
    pub(crate) fn places(&self) -> io::Result<(Place, Place)> {
        let socket = self.socket.borrow();
        Ok((place_of(&socket.local_address())?, place_of(&socket.remote_address())?))
    }
}

async fn write_all(output: &mut OutputStream<u8>, data: &[u8]) -> Result<(), ExceptionPtr> {
    output.write(data).await?;
    output.flush().await
}

/// Ends an attempt to connect that nobody waits for.
struct Attempt(Option<Rc<RefCell<Socket>>>);

impl Drop for Attempt {
    fn drop(&mut self) {
        if let Some(socket) = &self.0 {
            // An attempt that fails to stop ends by itself.
            let _ = socket.borrow_mut().shutdown();
        }
    }
}

async fn connect(to: SocketAddress, from: SocketAddress) -> io::Result<ConnectedSocket> {
    let socket = Rc::new(RefCell::new(make_socket()));
    let mut attempt = Attempt(Some(Rc::clone(&socket)));
    let connected = detached(async move {
        let connecting = socket.borrow_mut().connect(to, from, Transport::TCP);
        connecting.await
    });
    let connected = connected.await?;
    attempt.0 = None;
    connected.map_err(|e| io_error(&e))
}

fn unix_address(path: &Path) -> SocketAddress {
    use std::os::unix::ffi::OsStrExt as _;
    SocketAddress::from_unix_domain_addr(&UnixDomainAddr::new(path.as_os_str().as_bytes()))
}

/// A socket that listens in this core.
pub(crate) enum Listener {
    Tcp(rt_runtime::Listener),
    /// The core 0 has the socket and the others get their part of the connections from it.
    Unix(RefCell<ServerSocket>, PathBuf),
}

impl Listener {
    pub(crate) fn listen(address: SocketAddr, how: Listening) -> io::Result<Rc<Self>> {
        let mut options = rt_runtime::ListenOptions::default();
        options.backlog = how.backlog.unwrap_or(options.backlog);
        if how.by_hash {
            options.steer = rt_runtime::Steer::Hash;
        }
        rt_runtime::listen(address, options).map(|listener| Rc::new(Self::Tcp(listener)))
    }

    pub(crate) fn listen_unix(path: &Path) -> io::Result<Rc<Self>> {
        let listener = listen_with(unix_address(path), ListenOptions::default()).map_err(|e| io_error(&e))?;
        Ok(Rc::new(Self::Unix(RefCell::new(listener), path.to_owned())))
    }

    pub(crate) async fn accept(self: &Rc<Self>) -> io::Result<Rc<Stream>> {
        let listener = Rc::clone(self);
        let accepted = detached(async move {
            match &*listener {
                Self::Tcp(listener) => listener.accept().await.map(|(stream, _)| stream),
                Self::Unix(listener, _) => {
                    let accepting = listener.borrow_mut().accept();
                    let accepted = accepting.await.map_err(|e| io_error(&e))?;
                    Ok(TcpStream::over(accepted.connection))
                }
            }
        });
        accepted.await?.map(Stream::new)
    }

    pub(crate) fn place(&self) -> io::Result<Place> {
        match self {
            Self::Tcp(listener) => listener.local_address().map(Place::Ip),
            Self::Unix(_, path) => Ok(Place::Unix(path.to_string_lossy().into_owned())),
        }
    }

    /// Accepts no more: the call that waits fails, and the ones after it. A socket of the Unix domain loses its file.
    pub(crate) fn close(&self) {
        match self {
            Self::Tcp(listener) => listener.close(),
            Self::Unix(listener, path) => {
                listener.borrow_mut().abort_accept();
                if rt_runtime::core_id().0 == 0 {
                    // Somebody may have removed it before.
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }
}
