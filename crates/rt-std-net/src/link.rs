//! A connection for the crates of the library that speak a protocol over it: the clients of HTTP, of WebSocket and of mail.

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::net::IpAddr;
use std::path::Path;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use rt_abi::calls::{Ended, finish_later};
use rt_crypto::HashAlgorithm;
#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;
use rt_x509::SignatureAlgorithm;

use crate::error::NetError;
pub use crate::socket::patiently;
use crate::socket::{Secured, Stream, at_once};
use crate::streams::{Target, limited};
pub use crate::streams::{pause, sleep};
use crate::tls::options::{Client, ClientOptions};

/// Says why an address may not be used.
pub type Check = Rc<dyn Fn(IpAddr) -> Result<(), String>>;

/// How long the other side says nothing before [`Link::keep_alive`] asks it.
const SILENCE: Duration = Duration::from_secs(60);

/// A connection, with TLS or without it. Its copies are the same connection.
#[derive(Clone)]
pub struct Link {
    stream: Stream,
    protocol: Option<Vec<u8>>,
}

/// Random bytes, from the buffer of the core.
///
/// # Errors
///
/// When the kernel has none.
pub fn random<const N: usize>() -> Result<[u8; N], NetError> {
    crate::tls::random()
}

/// Whether this thread is a core, whose tasks wait for one another. Elsewhere every operation waits for the system.
#[must_use]
pub fn has_core() -> bool {
    #[cfg(target_os = "linux")]
    return engine_is_ready();
    #[cfg(not(target_os = "linux"))]
    false
}

/// Runs the operation of the call `id` of a program: in a task of the core, or, where there is no core, a step at a time
/// while the program goes on.
pub fn answer(id: i64, operation: impl Future<Output = Ended> + 'static) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return rt_runtime::calls::run(id, operation);
    }
    finish_later(id, patiently(operation));
}

/// Goes on with `operation` when nobody waits for it: in a task of the core, or at once where there is no core.
pub fn detach(operation: impl Future<Output = ()> + 'static) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return rt_runtime::spawn(operation);
    }
    // Without a core every operation ends the first time that it is polled.
    let _ = pin!(at_once(operation)).poll(&mut Context::from_waker(Waker::noop()));
}

/// Something that a core does again and again until this is dropped.
#[derive(Debug, Default)]
pub struct Every(Rc<Repeated>);

#[derive(Debug, Default)]
struct Repeated {
    is_over: Cell<bool>,
    waits: RefCell<Option<Waker>>,
}

impl Every {
    /// Runs `action` after each `time`, while it says that there will be more to do. Without a core it never runs.
    #[must_use]
    pub fn new(time: Duration, mut action: impl FnMut() -> bool + 'static) -> Self {
        let every = Self::default();
        let repeated = Rc::clone(&every.0);
        detach(async move {
            loop {
                let mut rings = pin!(sleep(time));
                let is_over = poll_fn(|context| {
                    if repeated.is_over.get() {
                        return Poll::Ready(true);
                    }
                    repeated.waits.replace(Some(context.waker().clone()));
                    rings.as_mut().poll(context).map(|()| false)
                });
                if is_over.await || !action() {
                    return;
                }
            }
        });
        every
    }
}

impl Drop for Every {
    fn drop(&mut self) {
        self.0.is_over.set(true);
        if let Some(waker) = self.0.waits.take() {
            waker.wake();
        }
    }
}

/// The time that is left of a limit.
#[derive(Clone, Copy, Debug)]
pub struct Limit(Option<Instant>);

impl Limit {
    /// A limit from now, or none.
    #[must_use]
    pub fn after(wait: Option<Duration>) -> Self {
        // A time that no clock reaches is no limit.
        Self(wait.and_then(|wait| Instant::now().checked_add(wait)))
    }

    /// What `operation` gives, or the error of `syscall` when the limit comes before.
    ///
    /// # Errors
    ///
    /// The one of `operation`, or `ETIMEDOUT`.
    pub async fn on<T>(
        self,
        syscall: &'static str,
        operation: impl Future<Output = Result<T, NetError>>,
    ) -> Result<T, NetError> {
        limited(self.left(), operation).await.unwrap_or_else(|| Err(NetError::late(syscall, "")))
    }

    fn left(self) -> Option<Duration> {
        self.0.map(|end| end.saturating_duration_since(Instant::now()))
    }
}

impl Link {
    /// Connects to the first address of a host that answers, of those that `check` accepts.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the name, of the connection or of the limit, and `ERR_DESTINATION_BLOCKED` when `check` accepts
    /// no address of the host.
    pub async fn connect(host: &str, port: u16, limit: Limit, check: Option<Check>) -> Result<Self, NetError> {
        let stream = Target::new(host, port, limit.left(), check).connect().await?;
        Ok(Self { stream, protocol: None })
    }

    /// Connects to a socket of this machine.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection or of the limit.
    pub async fn connect_unix(path: &Path, limit: Limit) -> Result<Self, NetError> {
        let place = path.to_string_lossy();
        let connected = async { Stream::connect_unix(path).await.map_err(NetError::of("connect", &place)) };
        Ok(Self { stream: limit.on("connect", connected).await?, protocol: None })
    }

    /// Asks the other side whether it lives when it says nothing for a while, so that who waits for its words knows that
    /// it is gone. Without a core nothing asks.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection.
    pub fn keep_alive(&self) -> Result<(), NetError> {
        if has_core() {
            self.stream.set_keep_alive(Some(SILENCE)).map_err(NetError::of("setsockopt", ""))
        } else {
            Ok(())
        }
    }

    /// Speaks TLS over the connection with the server `name`, and closes it when that fails.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the options, of the handshake or of the limit.
    pub async fn secure(self, name: &str, options: ClientOptions, limit: Limit) -> Result<Self, NetError> {
        let client = match Client::of(options) {
            Ok(client) => client,
            Err(error) => {
                self.close().await;
                return Err(error);
            }
        };
        let under = self.stream.clone();
        let handshake = async { Secured::connect(under, client, name).await.map_err(NetError::of("tls", "")) };
        match limited(limit.left(), handshake).await.unwrap_or_else(|| Err(NetError::late("tls", ""))) {
            Ok(secured) => {
                let protocol = secured.agreed(|state| state.alpn_protocol().map(<[u8]>::to_vec));
                Ok(Self { stream: Stream::Secured(Rc::new(secured)), protocol })
            }
            Err(error) => {
                self.close().await;
                Err(error)
            }
        }
    }

    /// The protocol that ALPN chose.
    #[must_use]
    pub fn protocol(&self) -> Option<&[u8]> {
        self.protocol.as_deref()
    }

    /// The digest of the certificate of the server, which ties a login to this connection (`tls-server-end-point` of RFC
    /// 5929, section 4.1). None without TLS, and for a certificate whose signature has no digest of its own.
    #[must_use]
    pub fn end_point(&self) -> Option<Vec<u8>> {
        let Stream::Secured(secured) = &self.stream else { return None };
        secured.agreed(|state| {
            let certificate = state.peer_certificates().first()?;
            let hash = match certificate.signature_algorithm {
                SignatureAlgorithm::RsaPkcs1(hash)
                | SignatureAlgorithm::RsaPss { hash, .. }
                | SignatureAlgorithm::Ecdsa(hash) => hash,
                SignatureAlgorithm::Ed25519 => return None,
            };
            let hash = if hash == HashAlgorithm::Sha1 { HashAlgorithm::Sha256 } else { hash };
            Some(hash.hash(certificate.der()).as_ref().to_vec())
        })
    }

    /// The next bytes, none at the end.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection.
    pub async fn read(&self) -> Result<Vec<u8>, NetError> {
        self.stream.read().await.map_err(NetError::of("read", ""))
    }

    /// Whether something came that nobody waits for, or the connection failed. What came is lost, so the connection serves
    /// no more. A connection that ended in order says so to its next read.
    pub async fn has_unasked(&self) -> bool {
        self.glance().await.is_some_and(|read| read.map_or(true, |data| !data.is_empty()))
    }

    /// What came until now, as [`Self::read`] gives it, or nothing when the next read would wait. What the core reads from
    /// now on is for the next one.
    pub async fn glance(&self) -> Option<Result<Vec<u8>, NetError>> {
        let mut read = pin!(patiently(self.read()));
        // It looks once and never waits, but a core reads for its tasks only, so it has to be in one.
        poll_fn(|context| {
            Poll::Ready(match read.as_mut().poll(context) {
                Poll::Ready(read) => Some(read),
                Poll::Pending => None,
            })
        })
        .await
    }

    /// Writes the bytes, after those of the calls before.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection.
    pub async fn write(&self, data: Vec<u8>) -> Result<(), NetError> {
        self.stream.write(data).await.map_err(NetError::of("write", ""))
    }

    /// Makes what it is writing fail: the other side may read no more, and [`Self::close`] waits for it.
    pub fn stop_writes(&self) {
        self.stream.stop_writes();
    }

    /// Closes the connection after what it is writing. A read that waits ends.
    pub async fn close(&self) {
        // Whoever closes has read all that it wanted, so an error here says nothing.
        let _ = self.stream.close().await;
    }
}
