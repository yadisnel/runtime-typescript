//! A connection with TLS over another connection.

use std::cell::{Cell, RefCell};
use std::io;
use std::net::Shutdown;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use rt_tls::conn::ENTROPY_LEN;
use rt_tls::{Connection, Error};

use crate::tls::options::Client;
use crate::tls::random;
use crate::tls::shared::Server;

/// What a write gives after the end of the writes, as in a connection without TLS.
const EPIPE: i32 = 32;

pub(crate) struct Stream {
    under: super::Stream,
    /// In the heap: every future over the connection would have a copy.
    state: RefCell<Box<Connection>>,
    /// Where a client keeps the sessions that the server gives, and the name of the server.
    sessions: Option<(Rc<Client>, String)>,
    /// Whether the program wants to read no more.
    has_stopped: Cell<bool>,
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

fn entropy() -> io::Result<[u8; ENTROPY_LEN]> {
    random().map_err(io::Error::other)
}

impl Stream {
    /// Starts TLS with the server `name`. The connection `under` is the caller's to close when this fails.
    pub(crate) async fn connect(under: super::Stream, client: Rc<Client>, name: &str) -> io::Result<Self> {
        // The zone says how to reach the server from here, and no certificate has it.
        let name = super::split_zone(name).map_or(name, |(address, _)| address);
        let session = client.session(name);
        let state = Connection::client(Arc::clone(&client.config), Some(name), now_ms(), &entropy()?, session);
        Self::start(under, Box::new(state.map_err(io::Error::other)?), Some((client, name.to_owned()))).await
    }

    /// Waits for a client to start TLS.
    pub(crate) async fn accept(under: super::Stream, server: &Server) -> io::Result<Self> {
        let state = Box::new(Connection::server(server.config(), now_ms(), &entropy()?));
        Self::start(under, state, None).await
    }

    async fn start(
        under: super::Stream,
        state: Box<Connection>,
        sessions: Option<(Rc<Client>, String)>,
    ) -> io::Result<Self> {
        let stream = Self { under, state: RefCell::new(state), sessions, has_stopped: Cell::default() };
        // What the other side sent before it left says more than a write that failed.
        let _ = stream.flush().await;
        while stream.state.borrow().is_handshaking() {
            let data = match Box::pin(stream.under.read()).await {
                Err(e) if e.raw_os_error().is_some_and(|errno| rt_std_fs::posix_name(errno) == "ECONNRESET") => vec![],
                read => read?,
            };
            if data.is_empty() {
                return Err(io::Error::other(Error::Closed));
            }
            let fed = stream.state.borrow_mut().feed(&data);
            let _ = stream.flush().await;
            fed.map_err(io::Error::other)?;
        }
        stream.keep_sessions();
        Ok(stream)
    }

    /// Sends what the state has for the other side.
    async fn flush(&self) -> io::Result<()> {
        let data = self.state.borrow_mut().take_output();
        if data.is_empty() { Ok(()) } else { Box::pin(self.under.write(data)).await }
    }

    /// Sends it without waiting.
    pub(super) fn flush_alone(&self) {
        let data = self.state.borrow_mut().take_output();
        if !data.is_empty() {
            self.under.write_alone(&data);
        }
    }

    /// Sends `data` without waiting. The other side may have left before.
    pub(super) fn write_alone(&self, data: &[u8]) {
        let _ = self.state.borrow_mut().write(data);
        self.flush_alone();
    }

    fn keep_sessions(&self) {
        if let Some((client, name)) = &self.sessions {
            client.keep(name, self.state.borrow_mut().take_tickets());
        }
    }

    /// The next bytes, none at the end. Each part that arrives goes to the state before anybody asks for the next one, so
    /// several reads at once keep the order.
    pub(crate) async fn read(&self) -> io::Result<Vec<u8>> {
        loop {
            let data = self.state.borrow_mut().read();
            if !data.is_empty() {
                return Ok(data);
            }
            if self.has_stopped.get() || self.state.borrow().peer_closed() {
                return Ok(data);
            }
            let read = Box::pin(self.under.read()).await?;
            if read.is_empty() {
                let has_ended = self.has_stopped.get() || self.state.borrow().peer_closed();
                return if has_ended { Ok(read) } else { Err(io::ErrorKind::ConnectionReset.into()) };
            }
            let fed = self.state.borrow_mut().feed(&read);
            let flushed = self.flush().await;
            fed.map_err(io::Error::other)?;
            flushed?;
            self.keep_sessions();
        }
    }

    pub(crate) async fn write(&self, data: &[u8]) -> io::Result<()> {
        let written = self.state.borrow_mut().write(data);
        let flushed = self.flush().await;
        match written {
            Err(Error::Closed) => Err(io::Error::from_raw_os_error(EPIPE)),
            Err(error) => Err(io::Error::other(error)),
            Ok(()) => flushed,
        }
    }

    /// Says that nothing more comes, unless the connection failed before.
    fn end_writes(&self) {
        let _ = self.state.borrow_mut().close();
    }

    pub(crate) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        if how != Shutdown::Write {
            self.has_stopped.set(true);
        }
        if how != Shutdown::Read {
            self.end_writes();
            self.flush_alone();
        }
        self.under.shutdown(how)
    }

    pub(crate) async fn close(&self) -> io::Result<()> {
        self.has_stopped.set(true);
        self.end_writes();
        // The other side may have left before.
        let _ = self.flush().await;
        Box::pin(self.under.close()).await
    }

    pub(crate) fn under(&self) -> &super::Stream {
        &self.under
    }

    /// Calls `see` with what the two sides agreed.
    pub(crate) fn agreed<T>(&self, see: impl FnOnce(&Connection) -> T) -> T {
        see(&self.state.borrow())
    }
}
