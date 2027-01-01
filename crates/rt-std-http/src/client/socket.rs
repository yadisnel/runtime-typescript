//! A WebSocket that this program started.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use rt_http_proto::http1::{self, Limits, ResponseReader};
use rt_std_net::link::{Limit, Link, random};
use rt_std_net::wait::Waiters;
use rt_std_net::{ClientOptions, NetError};

use super::{HOST, HTTP1, MAX_CONNECT};
use crate::ws::handshake::{Agreed, KEY, Request as Handshake};
use crate::ws::{Conn, Event, SendError, Settings, Side, close};

/// How long a side that ends waits for the other one.
const LAST_WAIT: Duration = Duration::from_secs(5);

/// Where a WebSocket goes, and how.
#[derive(Clone, Debug, Default)]
pub struct Target {
    /// Whether the URL is of `wss:`.
    pub is_tls: bool,
    /// The host of the URL, with brackets when it is an IPv6 address.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The path of the URL with its query.
    pub path: String,
    /// The fields of the program.
    pub headers: Vec<(String, String)>,
    /// The protocols that the program offers.
    pub protocols: Vec<String>,
    /// Whether to offer `permessage-deflate`.
    pub compress: bool,
    /// The options of TLS.
    pub tls: ClientOptions,
}

/// The end of a WebSocket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    /// The code: 1005 for an end without one, and 1006 for a connection that ended without a word.
    pub code: u16,
    /// Why, in the words of whoever ended it.
    pub reason: String,
}

/// What comes from the other side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A text.
    Text(String),
    /// Some bytes.
    Binary(Vec<u8>),
}

/// An open WebSocket.
pub struct Socket {
    link: Link,
    conn: RefCell<Conn>,
    agreed: Agreed,
    messages: RefCell<VecDeque<Message>>,
    end: RefCell<Option<End>>,
    /// The bytes of the program that the system has not taken.
    buffered: Cell<usize>,
    is_reading: Cell<bool>,
    changes: Waiters,
}

impl fmt::Debug for Socket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Socket").field("agreed", &self.agreed).field("end", &self.end).finish_non_exhaustive()
    }
}

/// The turn of whoever reads for all.
struct Reading<'a>(&'a Socket);

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.0.is_reading.set(false);
        self.0.changes.wake();
    }
}

enum Step<'a> {
    Has(Message),
    Over(End),
    Reads(Reading<'a>),
}

fn mask() -> [u8; 4] {
    // The kernel gave random bytes for the key, so it has them for the masks.
    random().expect("random bytes")
}

fn refused(why: impl fmt::Display) -> NetError {
    let code = "ERR_WS_HANDSHAKE";
    NetError { code, syscall: "connect", message: format!("connect {code}: {why}") }
}

fn unsent(why: SendError) -> NetError {
    let code = if why == SendError::Closed { "ERR_WS_CLOSED" } else { "ERR_WS_ARGUMENT" };
    NetError { code, syscall: "write", message: format!("write {code}: {why}") }
}

/// Asks for a WebSocket on a connection. Gives what they agreed and the first bytes of the server.
async fn shake(link: &Link, target: &Target) -> Result<(Agreed, Vec<u8>), NetError> {
    let handshake = Handshake::new(random::<KEY>()?, target.protocols.clone(), target.compress);
    let usual = if target.is_tls { 443 } else { 80 };
    let is_host = |(name, _): &&(String, String)| name.eq_ignore_ascii_case(HOST);
    let host = match target.headers.iter().find(is_host) {
        Some((_, host)) => host.clone(),
        None if target.port == usual => target.host.clone(),
        None => format!("{}:{}", target.host, target.port),
    };
    let mut request = http1::Request::new("GET", &target.path).header("Host", &host);
    request.headers.extend(handshake.fields());
    request.headers.extend(target.headers.iter().filter(|field| !is_host(field)).cloned());
    link.write(request.encode().map_err(refused)?).await?;
    // The body of an answer that is no WebSocket is not for the program.
    let mut reader = ResponseReader::new(Limits { max_body: MAX_CONNECT, ..Limits::default() });
    loop {
        let data = link.read().await?;
        if data.is_empty() {
            return Err(refused("the server closed the connection"));
        }
        let whole = reader.feed(&data).map_err(refused)?;
        let rest = reader.rest().to_vec();
        if let Some(head) = whole.or_else(|| reader.partial().cloned()) {
            let agreed = handshake.check(head.status, &head.headers).map_err(refused)?;
            return Ok((agreed, rest));
        }
    }
}

impl Socket {
    /// Connects and agrees on a WebSocket, in the time of `limit`.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection or of the limit, and `ERR_WS_HANDSHAKE` when the server starts no WebSocket.
    pub async fn connect(target: &Target, max_message: usize, limit: Limit) -> Result<Self, NetError> {
        let host = target.host.trim_start_matches('[').trim_end_matches(']');
        let mut link = Link::connect(host, target.port, limit, None).await?;
        if target.is_tls {
            let options = ClientOptions { alpn: vec![HTTP1.to_owned()], ..target.tls.clone() };
            link = link.secure(host, options, limit).await?;
        }
        let (agreed, rest) = match limit.on("connect", shake(&link, target)).await {
            Ok(agreed) => agreed,
            Err(error) => {
                link.close().await;
                return Err(error);
            }
        };
        let conn = Conn::new(Settings { side: Side::Client(mask), compress: agreed.compress, max_message });
        let socket = Self {
            link,
            conn: RefCell::new(conn),
            agreed,
            messages: RefCell::default(),
            end: RefCell::default(),
            buffered: Cell::default(),
            is_reading: Cell::default(),
            changes: Waiters::default(),
        };
        socket.take(&rest);
        Ok(socket)
    }

    /// What the two sides agreed.
    #[must_use]
    pub fn agreed(&self) -> &Agreed {
        &self.agreed
    }

    /// The bytes of the program that the system has not taken.
    #[must_use]
    pub fn buffered(&self) -> usize {
        self.buffered.get()
    }

    /// Keeps what some bytes of the server complete.
    fn take(&self, data: &[u8]) {
        let events = self.conn.borrow_mut().feed(data);
        for event in events {
            self.keep(event);
        }
    }

    fn keep(&self, event: Event) {
        match event {
            Event::Text(text) => self.messages.borrow_mut().push_back(Message::Text(text)),
            Event::Binary(data) => self.messages.borrow_mut().push_back(Message::Binary(data)),
            Event::Close { code, reason } => {
                self.end.borrow_mut().get_or_insert(End { code, reason });
            }
            Event::Ping(_) | Event::Pong(_) => {}
        }
    }

    /// Writes what the state has for the other side.
    async fn flush(&self) -> Result<(), NetError> {
        let out = self.conn.borrow_mut().take_output();
        if out.is_empty() { Ok(()) } else { self.link.write(out).await }
    }

    /// Reads once, for whoever waits.
    async fn read(&self) {
        // A connection that fails is one that ended without a word.
        let data = self.link.read().await.unwrap_or_default();
        if data.is_empty() {
            let end = self.conn.borrow_mut().finish();
            if let Some(event) = end {
                self.keep(event);
            }
        } else {
            self.take(&data);
            // The next read finds the end of a connection that takes no more.
            let _ = self.flush().await;
        }
        if self.end.borrow().is_some() {
            self.link.close().await;
        }
    }

    fn step(&self) -> Option<Step<'_>> {
        if let Some(message) = self.messages.borrow_mut().pop_front() {
            return Some(Step::Has(message));
        }
        self.look_at_end()
    }

    /// The end, or the turn to read until it comes.
    fn look_at_end(&self) -> Option<Step<'_>> {
        if let Some(end) = self.end.borrow().as_ref() {
            return Some(Step::Over(end.clone()));
        }
        (!self.is_reading.replace(true)).then(|| Step::Reads(Reading(self)))
    }

    /// The next message, or the end after all of them.
    ///
    /// # Errors
    ///
    /// The [`End`].
    pub async fn next(&self) -> Result<Message, End> {
        loop {
            match self.changes.until(|| self.step()).await {
                Step::Has(message) => return Ok(message),
                Step::Over(end) => return Err(end),
                Step::Reads(_reading) => self.read().await,
            }
        }
    }

    /// Sends a message, and waits until the system takes it.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection, and `ERR_WS_CLOSED` after the end of this side.
    pub async fn send(&self, message: &Message) -> Result<(), NetError> {
        let length = match message {
            Message::Text(text) => {
                self.conn.borrow_mut().send_text(text).map_err(unsent)?;
                text.len()
            }
            Message::Binary(data) => {
                self.conn.borrow_mut().send_binary(data).map_err(unsent)?;
                data.len()
            }
        };
        self.buffered.set(self.buffered.get() + length);
        let written = self.flush().await;
        self.buffered.set(self.buffered.get() - length);
        written
    }

    /// Ends the WebSocket with a code, or without one, and waits for the other side for a few seconds. The messages that
    /// came before its end stay for [`Socket::next`].
    ///
    /// # Errors
    ///
    /// `ERR_WS_ARGUMENT` for a code or a reason that an end cannot have.
    pub async fn close(&self, code: Option<u16>, reason: &str) -> Result<End, NetError> {
        // The other codes are of the protocol (RFC 6455, section 7.4.2).
        if code.is_some_and(|code| code != close::NORMAL && !(3000..=4999).contains(&code)) {
            return Err(unsent(SendError::Code));
        }
        self.conn.borrow_mut().close(code, reason).map_err(unsent)?;
        let ended = async {
            // The next read finds the end of a connection that takes no more.
            let _ = self.flush().await;
            loop {
                match self.changes.until(|| self.look_at_end()).await {
                    Step::Over(end) => return Ok(end),
                    Step::Reads(_reading) => self.read().await,
                    Step::Has(_) => {}
                }
            }
        };
        if let Ok(end) = Limit::after(Some(LAST_WAIT)).on("close", ended).await {
            return Ok(end);
        }
        self.link.close().await;
        let end = End { code: close::ABNORMAL, reason: String::new() };
        let end = self.end.borrow_mut().get_or_insert(end).clone();
        self.changes.wake();
        Ok(end)
    }
}
