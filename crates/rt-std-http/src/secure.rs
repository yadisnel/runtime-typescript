//! TLS between the socket of a connection and its protocol (032 FR-004): bytes in and bytes out, without any I/O.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use rt_http_proto::http2::Protocol;
use rt_std_net::NetError;
use rt_std_net::acme::challenges::ALPN;
use rt_std_net::link::random;
use rt_tls::{Connection, ENTROPY_LEN, ServerConfig};

/// The names of the protocols in ALPN, the preferred one first.
pub const PROTOCOLS: [&[u8]; 2] = [b"h2", b"http/1.1"];

/// What a handshake agrees on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreed {
    /// The requests come over this protocol.
    Http(Protocol),
    /// It is the authority that looks for the proof of a domain: nothing follows (RFC 8737, section 3).
    Proof,
}

/// What some bytes of the socket had inside.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Opened {
    /// What the sides agreed on, when the handshake has just ended.
    pub agreed: Option<Agreed>,
    /// What the client says.
    pub bytes: Vec<u8>,
    /// Whether the client says nothing more, or cannot be understood.
    pub is_over: bool,
}

/// The TLS of one connection of a server.
#[derive(Debug)]
pub struct Secure {
    /// In the heap: the futures of the connection would have a copy.
    state: Box<Connection>,
    has_agreed: bool,
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

impl Secure {
    /// A connection that waits for the first message of its client.
    ///
    /// # Errors
    ///
    /// When the kernel gives no random bytes.
    pub fn new(config: Arc<ServerConfig>) -> Result<Self, NetError> {
        let state = Box::new(Connection::server(config, now_ms(), &random::<ENTROPY_LEN>()?));
        Ok(Self { state, has_agreed: false })
    }

    /// Takes bytes of the socket. There may be an answer to them in [`Secure::take_output`], also when they are wrong.
    pub fn receive(&mut self, sealed: &[u8]) -> Opened {
        let is_wrong = self.state.feed(sealed).is_err();
        let has_ended = !self.has_agreed && !is_wrong && !self.state.is_handshaking();
        self.has_agreed |= has_ended;
        let agreed = has_ended.then(|| match self.state.alpn_protocol() {
            Some(ALPN) => Agreed::Proof,
            Some(name) if name == PROTOCOLS[0] => Agreed::Http(Protocol::Http2),
            _ => Agreed::Http(Protocol::Http1),
        });
        Opened { agreed, bytes: self.state.read(), is_over: is_wrong || self.state.peer_closed() }
    }

    /// Seals `data` for the client; whether it goes. It does not before the handshake ends, nor after the last record
    /// that the key may seal.
    #[must_use]
    pub fn send(&mut self, data: &[u8]) -> bool {
        self.state.write(data).is_ok()
    }

    /// Says to the client that nothing more comes.
    pub fn close(&mut self) {
        // There is nobody to tell that the connection had failed.
        let _ = self.state.close();
    }

    /// The bytes for the socket.
    pub fn take_output(&mut self) -> Vec<u8> {
        self.state.take_output()
    }

    /// Whether the key is near its last record, so the connection ends after the answers under way (032 FR-014).
    #[must_use]
    pub fn is_spent(&self) -> bool {
        self.state.should_reconnect()
    }
}
