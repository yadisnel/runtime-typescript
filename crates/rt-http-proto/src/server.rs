//! One connection of the HTTP port without I/O: HTTP/1.1 or HTTP/2, as ALPN
//! chose or, without TLS, as the first bytes say, behind one interface. Requests come out of
//! [`Conn::feed`] with an id; each is answered whole ([`Conn::respond`]), with a body that the server has
//! ([`Conn::respond_apart`], for files) or as a stream of bytes ([`Conn::start_stream`], for Server-Sent Events). HTTP/1.1 answers go out in the order of their
//! requests, a stream in chunks; a request the protocol layer refuses (`413`, `431`, a malformed
//! one) is answered here with its problem document (RFC 9457). The connection keeps the time of
//! its activity for the deadlines of [`crate::limits`].

#[path = "server_apart.rs"]
mod apart;
#[path = "server_hints.rs"]
mod hints;
#[path = "server_out.rs"]
mod out;
#[path = "server_parts.rs"]
mod parts;

use std::borrow::Cow;
use std::collections::{BTreeMap, VecDeque};

use crate::early::Early;
use crate::fields::Answer;
use crate::http1::{Limits, Request, chunk};
use crate::http2::{self, Event as H2Event, Protocol};
use crate::limits::{self, Timeouts};
use crate::server1::{Asked, RequestReader, SERVER_LIMITS, encode_head, reason_phrase};

use out::Output;

pub use apart::Part;

/// The media type of a problem document (RFC 9457).
pub const PROBLEM_JSON: &str = "application/problem+json";

/// What a connection gives its server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Incoming {
    /// A request to answer under `id`.
    Request {
        /// What the answer names.
        id: u32,
        /// The request; `host` holds the `:authority` of an HTTP/2 one.
        request: Request,
    },
    /// A request whose body passes its limit, or that [`Conn::hand_early`] chooses, without the body: its client waits
    /// for [`Conn::allow`] or for an answer. It comes only with [`Settings::holds_large`].
    Large {
        /// What the answer names.
        id: u32,
        /// The request.
        request: Request,
    },
    /// The body of the request `id`, which came as [`Incoming::Large`].
    Body {
        /// The request.
        id: u32,
        /// The bytes, or the status of the answer that the client gets instead.
        body: Result<Vec<u8>, u16>,
    },
    /// The stream of the request `id` was reset (HTTP/2): what runs for it stops.
    Cancelled {
        /// The request.
        id: u32,
    },
}

/// A whole answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// Status.
    pub status: u16,
    /// Fields, without those of the framing.
    pub headers: Vec<(String, String)>,
    /// Body.
    pub body: Vec<u8>,
}

impl Response {
    /// The problem document of a status with no more to say (RFC 9457, section 4.2.1).
    #[must_use]
    pub fn problem(status: u16) -> Response {
        let body = format!(
            "{{\"type\":\"about:blank\",\"title\":\"{}\",\"status\":{status}}}",
            reason_phrase(status)
        );
        Response {
            status,
            headers: vec![("Content-Type".to_owned(), PROBLEM_JSON.to_owned())],
            body: body.into_bytes(),
        }
    }
}

/// The settings of the connections of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// HTTP/1.1 limits.
    pub http1: Limits,
    /// HTTP/2 settings.
    pub http2: http2::Settings,
    /// The times of both.
    pub timeouts: Timeouts,
    /// Whether the server gets the requests whose body passes its limit, to say how much of it goes on. They get a `413`
    /// otherwise.
    pub holds_large: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            http1: SERVER_LIMITS,
            http2: http2::Settings::default(),
            timeouts: Timeouts::default(),
            holds_large: false,
        }
    }
}

/// How far the answer to a request of HTTP/1.1 is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    /// Nothing was written.
    Waiting,
    /// Its body goes in chunks.
    Chunks,
    /// Its body ends with the connection (a client of HTTP/1.0 reads no chunks).
    UntilClose,
    /// Its body is dropped, since the method or the status has none.
    NoBody,
    /// The server writes its body to the socket.
    Apart(apart::Rest),
    /// It is whole.
    Done,
}

/// The answer to a request of HTTP/1.1, kept until those before it are written.
#[derive(Debug)]
struct Slot {
    output: Output,
    progress: Progress,
    asked: Asked,
}

impl Slot {
    fn new(asked: Asked) -> Slot {
        Slot { output: Output::default(), progress: Progress::Waiting, asked }
    }

    /// Writes a whole answer.
    fn respond(&mut self, r: Response, reason: &str) {
        let answer = Answer::new(r.status, &r.headers, self.asked.head, Some(r.body.len()))
            .with_reason(reason);
        self.asked.close |= answer.close;
        self.output.push(encode_head(&answer, self.asked, false));
        if answer.has_body {
            self.output.push(r.body);
        }
        self.progress = Progress::Done;
    }

    /// Writes the status and fields of an answer whose body goes in pieces.
    fn start(&mut self, status: u16, headers: &[(String, String)]) {
        let answer = Answer::new(status, headers, self.asked.head, None);
        // A `HEAD` is told of the chunks a `GET` would have.
        let chunked = !self.asked.http10
            && answer.length.is_none()
            && (answer.has_body || (self.asked.head && status_has_body(answer.status)));
        self.progress = match (answer.has_body, chunked) {
            (false, _) => Progress::NoBody,
            (true, true) => Progress::Chunks,
            (true, false) => Progress::UntilClose,
        };
        self.asked.close |= answer.close || self.progress == Progress::UntilClose;
        self.output.push(encode_head(&answer, self.asked, chunked));
    }

    /// Writes more of the body.
    fn stream(&mut self, bytes: &[u8]) {
        match self.progress {
            Progress::Chunks => self.output.push(chunk(bytes)),
            Progress::UntilClose => self.output.push(bytes.to_vec()),
            Progress::Waiting | Progress::NoBody | Progress::Apart(_) | Progress::Done => {}
        }
    }

    /// Ends the body.
    fn end(&mut self) {
        if self.progress == Progress::Chunks {
            self.output.push(chunk(&[]));
        }
        if !matches!(self.progress, Progress::Waiting | Progress::Apart(_)) {
            self.progress = Progress::Done;
        }
    }
}

/// Whether the answer of `status` to a `GET` has a body.
fn status_has_body(status: u16) -> bool {
    Answer::new(status, &[], false, None).has_body
}

/// A connection of HTTP/1.1.
#[derive(Debug)]
struct Http1 {
    reader: RequestReader,
    /// The requests without their answer written, in order.
    order: VecDeque<u32>,
    slots: BTreeMap<u32, Slot>,
    /// The client waits for a `100 Continue`, which goes after the answers before it.
    owes_continue: bool,
    /// The last request, when the server has it and its body has not arrived.
    large: Option<u32>,
    /// The server takes that body in parts.
    in_parts: bool,
}

impl Http1 {
    /// Writes in `out` the answers whose turn it is: whole ones, and what a stream has so far.
    /// Whether the connection closes after them.
    fn flush(&mut self, out: &mut Output) -> bool {
        while let Some(id) = self.order.front() {
            let Some(s) = self.slots.get_mut(id) else {
                break;
            };
            out.append(&mut s.output);
            if s.progress != Progress::Done {
                break;
            }
            let close = s.asked.close;
            self.slots.remove(id);
            self.order.pop_front();
            if close {
                self.order.clear();
                self.slots.clear();
                return true;
            }
        }
        let is_turn = self.order.front().is_none_or(|id| self.large == Some(*id));
        if is_turn && std::mem::take(&mut self.owes_continue) {
            out.push(b"HTTP/1.1 100 Continue\r\n\r\n".to_vec());
        }
        false
    }

    /// The bytes of the answers that wait for the one before them.
    fn behind(&self) -> usize {
        self.slots.values().map(|slot| slot.output.len()).sum()
    }

    /// Whether the fields of a request are arriving.
    fn in_head(&self) -> bool {
        self.order.len() < limits::MAX_PIPELINED && self.reader.in_head()
    }

    /// Whether what has arrived may go on: the body of the last request, or a new one.
    fn has_room(&self) -> bool {
        self.large.is_some() || self.order.len() < limits::MAX_PIPELINED
    }

    /// Gives the server the body of the request `id`; whether the connection closes after its answer.
    fn end_large(
        &mut self,
        id: u32,
        body: Result<Vec<u8>, u16>,
        found: &mut Vec<Incoming>,
    ) -> bool {
        (self.large, self.in_parts) = (None, false);
        self.owes_continue = false;
        let closes = self.slots.get_mut(&id).is_none_or(|slot| {
            slot.asked.close |= body.is_err();
            slot.asked.close
        });
        found.push(Incoming::Body { id, body });
        closes
    }

    /// The request whose body waits for the server, the first time.
    fn new_large(&mut self) -> Option<crate::server1::Incoming> {
        if self.large.is_some() { None } else { self.reader.large() }
    }
}

#[derive(Debug)]
enum Wire {
    /// Without TLS, before the first bytes tell.
    Undecided(Vec<u8>),
    Http1(Box<Http1>),
    Http2(Box<http2::Connection>),
    /// Another protocol, which HTTP/1.1 changed to, with the bytes of it that have arrived.
    Switched(Vec<u8>),
}

/// One connection.
#[derive(Debug)]
pub struct Conn {
    settings: Settings,
    wire: Wire,
    out: Output,
    next_id: u32,
    last_activity_ms: u64,
    partial_since_ms: Option<u64>,
    closing: bool,
    /// The next answer is the last one.
    draining: bool,
    /// The bodies of HTTP/2 that the server has, and the last one that had its turn.
    apart: BTreeMap<u32, apart::Rest>,
    last_apart: u32,
    /// The requests that the server gets before their body.
    early: Early,
}

impl Conn {
    /// A connection that speaks `protocol`, or that finds out from its first bytes (`None`,
    /// without TLS), opened at `now_ms`.
    #[must_use]
    pub fn new(protocol: Option<Protocol>, settings: Settings, now_ms: u64) -> Conn {
        let mut c = Conn {
            settings,
            wire: Wire::Undecided(Vec::new()),
            out: Output::default(),
            next_id: 1,
            last_activity_ms: now_ms,
            partial_since_ms: None,
            closing: false,
            draining: false,
            apart: BTreeMap::new(),
            last_apart: 0,
            early: Early::default(),
        };
        if let Some(p) = protocol {
            c.start(p);
        }
        c
    }

    fn start(&mut self, p: Protocol) {
        self.wire = match p {
            Protocol::Http1 => {
                let mut reader = RequestReader::new(self.settings.http1);
                if self.settings.holds_large {
                    reader.hold_large();
                }
                reader.hold_early(self.early.clone());
                Wire::Http1(Box::new(Http1 {
                    reader,
                    order: VecDeque::new(),
                    slots: BTreeMap::new(),
                    owes_continue: false,
                    large: None,
                    in_parts: false,
                }))
            }
            Protocol::Http2 => {
                let mut h2 = http2::Connection::new(self.settings.http2);
                if self.settings.holds_large {
                    h2.hold_large();
                }
                h2.hold_early(self.early.clone());
                self.out.push(h2.take_output());
                Wire::Http2(Box::new(h2))
            }
        };
    }

    /// The protocol of HTTP, once known and until [`Conn::switch`].
    #[must_use]
    pub fn protocol(&self) -> Option<Protocol> {
        match self.wire {
            Wire::Undecided(_) | Wire::Switched(_) => None,
            Wire::Http1(_) => Some(Protocol::Http1),
            Wire::Http2(_) => Some(Protocol::Http2),
        }
    }

    /// Takes `bytes` that arrived at `now_ms`; the requests they complete. A connection of HTTP/1.1
    /// gives no more while [`limits::MAX_PIPELINED`] of them wait for their answer: once
    /// [`Conn::wants_read`] says so again, the next call gives those already here, also with no bytes.
    pub fn feed(&mut self, bytes: &[u8], now_ms: u64) -> Vec<Incoming> {
        self.last_activity_ms = now_ms;
        if self.closing {
            return Vec::new();
        }
        let mut bytes = Cow::Borrowed(bytes);
        if let Wire::Undecided(buf) = &mut self.wire {
            buf.extend_from_slice(&bytes);
            if let Some(p) = http2::sniff(buf) {
                bytes = Cow::Owned(std::mem::take(buf));
                self.start(p);
            }
        }
        let found = match &mut self.wire {
            Wire::Http2(h2) => {
                h2.set_time(now_ms);
                let events = h2.feed(&bytes);
                if self.draining {
                    h2.go_away_after_a_stream();
                }
                self.out.push(h2.take_output());
                self.take_h2(events)
            }
            Wire::Http1(_) => self.take_h1(&bytes),
            Wire::Switched(received) => {
                received.extend_from_slice(&bytes);
                Vec::new()
            }
            Wire::Undecided(_) => Vec::new(),
        };
        let partial = match &self.wire {
            Wire::Undecided(buf) => !buf.is_empty(),
            Wire::Http1(h1) => !self.is_full() && h1.in_head(),
            Wire::Http2(h2) => h2.in_head(),
            Wire::Switched(_) => false,
        };
        self.partial_since_ms = partial.then(|| self.partial_since_ms.unwrap_or(now_ms));
        found
    }

    /// Whether the client has not read so much of its answers that it gets no more.
    #[must_use]
    pub fn is_full(&self) -> bool {
        let behind = if let Wire::Http1(h1) = &self.wire { h1.behind() } else { 0 };
        self.out.len() + behind >= limits::MAX_OUTPUT
    }

    /// Whether the connection takes more bytes: not while [`limits::MAX_OUTPUT`] bytes wait for the client, too many
    /// requests of HTTP/1.1 wait for their answer, a body for [`Conn::allow`], or a part of one for [`Conn::take_part`].
    #[must_use]
    pub fn wants_read(&self) -> bool {
        match &self.wire {
            Wire::Http1(_) | Wire::Http2(_) if self.is_full() => false,
            Wire::Http1(h1) => {
                !self.closing && h1.has_room() && h1.reader.large().is_none() && !h1.has_part()
            }
            Wire::Undecided(_) | Wire::Http2(_) | Wire::Switched(_) => !self.closing,
        }
    }

    fn take_h2(&mut self, events: Vec<H2Event>) -> Vec<Incoming> {
        let mut found = Vec::new();
        for e in events {
            match e {
                H2Event::Request { stream, request } => {
                    found.push(Incoming::Request { id: stream, request });
                }
                H2Event::Large { stream, request } => {
                    found.push(Incoming::Large { id: stream, request });
                }
                H2Event::Body { stream, body } => found.push(Incoming::Body { id: stream, body }),
                H2Event::Refused { stream, status } => {
                    self.respond(stream, Response::problem(status));
                }
                H2Event::Reset { stream, .. } => found.push(Incoming::Cancelled { id: stream }),
                H2Event::GoAway { .. } => {}
                H2Event::Failed { .. } => self.closing = true,
            }
        }
        found
    }

    fn take_h1(&mut self, bytes: &[u8]) -> Vec<Incoming> {
        let mut found = Vec::new();
        let is_full = self.is_full();
        let Wire::Http1(h1) = &mut self.wire else {
            return found;
        };
        h1.reader.push(bytes);
        while !self.closing && h1.has_room() && (!is_full || h1.large.is_some()) {
            let id = self.next_id;
            let read = h1.reader.next_request();
            if let Some(id) = h1.large {
                let body = read.map(|incoming| incoming.map(|incoming| incoming.request.body));
                if let Some(body) = body.map_err(|refused| refused.status).transpose() {
                    self.closing = h1.end_large(id, body, &mut found);
                    continue;
                }
                h1.owes_continue |= h1.reader.wants_continue();
                break;
            }
            let slot = match read {
                Ok(Some(incoming)) => {
                    h1.owes_continue = false;
                    let mut asked = Asked::of(&incoming);
                    asked.close |= self.draining;
                    // Nothing after a request that closes the connection is read.
                    self.closing = asked.close;
                    found.push(Incoming::Request { id, request: incoming.request });
                    Slot::new(asked)
                }
                Ok(None) => {
                    let Some(incoming) = h1.new_large() else {
                        h1.owes_continue |= h1.reader.wants_continue();
                        break;
                    };
                    h1.owes_continue = false;
                    h1.large = Some(id);
                    let asked = Asked::of(&incoming);
                    found.push(Incoming::Large { id, request: incoming.request });
                    Slot::new(asked)
                }
                Err(refused) => {
                    h1.owes_continue = false;
                    self.closing = true;
                    let mut slot = Slot::new(Asked { close: true, ..Asked::default() });
                    slot.respond(Response::problem(refused.status), "");
                    slot
                }
            };
            self.next_id = id.wrapping_add(1);
            h1.order.push_back(id);
            h1.slots.insert(id, slot);
        }
        h1.flush(&mut self.out);
        found
    }

    /// Takes up to `max_body` bytes of the body of the request `id`, which came as [`Incoming::Large`]. Gives it if it is
    /// here, and [`Conn::feed`] does later.
    pub fn allow(&mut self, id: u32, max_body: usize, now_ms: u64) -> Vec<Incoming> {
        self.last_activity_ms = now_ms;
        match &mut self.wire {
            Wire::Http1(h1) if h1.large == Some(id) => {
                h1.reader.allow(max_body);
                self.take_h1(&[])
            }
            Wire::Http2(h2) => {
                let events = h2.allow(id, max_body);
                self.out.push(h2.take_output());
                self.take_h2(events)
            }
            Wire::Http1(_) | Wire::Undecided(_) | Wire::Switched(_) => Vec::new(),
        }
    }

    /// Changes the answer of `id` with `change` and writes what may go. An id the connection no longer
    /// has is ignored (its answer was given, or its client went away).
    fn with_slot(&mut self, id: u32, change: impl FnOnce(&mut Slot)) {
        let Wire::Http1(h1) = &mut self.wire else {
            return;
        };
        let Some(s) = h1.slots.get_mut(&id) else {
            return;
        };
        if h1.large == Some(id) {
            // The answer came before the body, which nobody reads.
            h1.large = None;
            s.asked.close = true;
            self.closing = true;
        }
        change(s);
        self.closing |= h1.flush(&mut self.out);
    }

    /// Does `send` on a connection of HTTP/2 and writes what may go.
    fn with_h2(
        &mut self,
        send: impl FnOnce(&mut http2::Connection) -> Result<(), http2::SendError>,
    ) {
        if let Wire::Http2(h2) = &mut self.wire {
            // A stream that was reset has nobody to answer.
            let _closed = send(h2);
            self.out.push(h2.take_output());
        }
    }

    /// Answers request `id` whole. An id the connection no longer has, or whose answer began, is
    /// ignored. The answer to a `HEAD` has the length of the body and not the body, and the fields that
    /// are not valid or belong to the framing are left out.
    pub fn respond(&mut self, id: u32, r: Response) {
        self.respond_with_reason(id, r, "");
    }

    /// Answers as [`respond`](Self::respond), with `reason` as the text of the status: the usual one when it is empty
    /// or is not one, and none in HTTP/2, which has no place for it.
    pub fn respond_with_reason(&mut self, id: u32, r: Response, reason: &str) {
        self.with_h2(|h2| h2.respond(id, r.status, &r.headers, &r.body));
        self.with_slot(id, |s| {
            if s.progress == Progress::Waiting {
                s.respond(r, reason);
            }
        });
    }

    /// Starts the answer of `id` as a stream: its status and fields now, its body in pieces.
    pub fn start_stream(&mut self, id: u32, status: u16, headers: &[(String, String)]) {
        self.with_h2(|h2| h2.send_headers(id, status, headers, false));
        self.with_slot(id, |s| {
            if s.progress == Progress::Waiting {
                s.start(status, headers);
            }
        });
    }

    /// More of the body of the stream `id`.
    pub fn stream(&mut self, id: u32, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.with_h2(|h2| h2.send_data(id, bytes, false));
        self.with_slot(id, |s| s.stream(bytes));
    }

    /// Whether the stream `id` takes more of its body: not while the client has not taken what it has. Nothing when nobody
    /// reads it: the answer has no body, or its request is gone.
    #[must_use]
    pub fn takes_more(&self, id: u32) -> Option<bool> {
        match &self.wire {
            Wire::Undecided(_) | Wire::Switched(_) => None,
            Wire::Http1(h1) => {
                let slot = h1.slots.get(&id)?;
                let has_body = matches!(slot.progress, Progress::Chunks | Progress::UntilClose);
                has_body.then_some(slot.output.is_empty() && self.out.is_empty())
            }
            Wire::Http2(h2) => {
                h2.takes_body(id).then(|| h2.pending(id) == 0 && self.out.is_empty())
            }
        }
    }

    /// Ends the stream `id`.
    pub fn end_stream(&mut self, id: u32) {
        self.with_h2(|h2| h2.send_data(id, &[], true));
        self.with_slot(id, Slot::end);
    }

    /// Answers request `id` with `101 Switching Protocols` and `fields`, which the caller knows to be right, after which
    /// the connection speaks the other protocol (RFC 9110, section 7.8): what arrives is for
    /// [`Conn::take_received`], and [`Conn::send`] writes. Whether it did: only a connection of HTTP/1.1 that owes no
    /// other answer can.
    pub fn switch(&mut self, id: u32, fields: &[(String, String)]) -> bool {
        let Wire::Http1(h1) = &self.wire else {
            return false;
        };
        let is_waiting =
            |s: &Slot| s.progress == Progress::Waiting && !s.asked.http10 && !s.asked.close;
        if h1.order.len() != 1 || !h1.slots.get(&id).is_some_and(is_waiting) {
            return false;
        }
        self.out.push(b"HTTP/1.1 101 Switching Protocols\r\n".to_vec());
        for (name, value) in fields {
            self.out.push(format!("{name}: {value}\r\n").into_bytes());
        }
        self.out.push(b"\r\n".to_vec());
        self.partial_since_ms = None;
        self.wire = Wire::Switched(h1.reader.rest().to_vec());
        true
    }

    /// Whether the connection speaks another protocol.
    #[must_use]
    pub fn is_switched(&self) -> bool {
        matches!(self.wire, Wire::Switched(_))
    }

    /// The bytes of the other protocol that have arrived since the last call.
    pub fn take_received(&mut self) -> Vec<u8> {
        match &mut self.wire {
            Wire::Switched(received) => std::mem::take(received),
            Wire::Undecided(_) | Wire::Http1(_) | Wire::Http2(_) => Vec::new(),
        }
    }

    /// Writes bytes of the other protocol.
    pub fn send(&mut self, bytes: &[u8]) {
        if self.is_switched() {
            self.out.push(bytes.to_vec());
        }
    }

    /// The next bytes to write, as many times as there are some: a large body comes alone, as the server gave it.
    /// Requests that had arrived may go on once it is no longer [`full`](Self::is_full), and [`Conn::feed`] gives them.
    pub fn take_output(&mut self) -> Vec<u8> {
        self.out.take()
    }

    /// When [`expire`](Self::expire) has something to end if nothing happens ([`Timeouts::deadline_ms`]).
    /// The other protocol of a connection has its own times.
    #[must_use]
    pub fn deadline_ms(&self) -> u64 {
        if self.is_switched() {
            return u64::MAX;
        }
        let own = self.settings.timeouts.deadline_ms(self.last_activity_ms, self.partial_since_ms);
        let stalled = match &self.wire {
            Wire::Http2(h2) => h2.stalled_since_ms(),
            Wire::Http1(_) | Wire::Undecided(_) | Wire::Switched(_) => None,
        };
        stalled.map_or(own, |since| own.min(since.saturating_add(self.settings.timeouts.idle_ms)))
    }

    /// Ends what waited too long at `now_ms`: the streams of HTTP/2 whose client does not read their answers, whose
    /// requests it gives as cancelled, and the connection when nothing happened in it.
    pub fn expire(&mut self, now_ms: u64) -> Vec<Incoming> {
        let mut cancelled = Vec::new();
        if self.is_switched() {
            return cancelled;
        }
        if let Wire::Http2(h2) = &mut self.wire
            && let Some(since) = now_ms.checked_sub(self.settings.timeouts.idle_ms)
        {
            let events = h2.reset_stalled(since);
            self.out.push(h2.take_output());
            cancelled = self.take_h2(events);
        }
        if self.settings.timeouts.deadline_ms(self.last_activity_ms, self.partial_since_ms)
            <= now_ms
        {
            self.close();
        }
        cancelled
    }

    /// The abuse for which the server ended the connection, if that was why.
    #[must_use]
    pub fn abuse(&self) -> Option<http2::Abuse> {
        match &self.wire {
            Wire::Http2(h2) => h2.abuse(),
            Wire::Http1(_) | Wire::Undecided(_) | Wire::Switched(_) => None,
        }
    }

    /// Says what time it is, before what the server gives the connection at it.
    pub fn set_time(&mut self, now_ms: u64) {
        if let Wire::Http2(h2) = &mut self.wire {
            h2.set_time(now_ms);
        }
    }

    /// Notes activity at `now_ms` that is not a read (an answer written, a stream that moved).
    pub fn touch(&mut self, now_ms: u64) {
        self.last_activity_ms = now_ms;
    }

    /// Whether the socket closes once the output is written: the client asked for it, an error
    /// ended the connection, or HTTP/2 ended.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        match &self.wire {
            Wire::Http2(h2) => self.closing || h2.is_closed(),
            Wire::Http1(h1) => self.closing && h1.order.is_empty(),
            Wire::Undecided(_) | Wire::Switched(_) => self.closing,
        }
    }

    /// Lets the connection end with what it has: a client of HTTP/1.1 reads `Connection: close` in the last answer that it
    /// waits for, or in that of its next request, and HTTP/2 says GOAWAY once it has had a stream. One that [`Conn::is_idle`] stays open, for its
    /// client may be sending a request.
    pub fn drain(&mut self) {
        if std::mem::replace(&mut self.draining, true) {
            return;
        }
        match &mut self.wire {
            Wire::Http2(h2) => {
                h2.go_away_after_a_stream();
                self.out.push(h2.take_output());
            }
            Wire::Http1(h1) if !h1.reader.is_partial() => {
                let last = h1.order.back().and_then(|id| h1.slots.get_mut(id));
                if let Some(last) = last {
                    last.asked.close = true;
                    self.closing = true;
                }
            }
            // The request that is arriving is the last one.
            Wire::Http1(_) | Wire::Undecided(_) | Wire::Switched(_) => {}
        }
    }

    /// Whether nothing is under way: no request is arriving and none waits for its answer.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        match &self.wire {
            Wire::Undecided(buf) => buf.is_empty(),
            Wire::Http1(h1) => h1.order.is_empty() && !h1.reader.is_partial(),
            Wire::Http2(h2) => h2.is_idle(),
            Wire::Switched(_) => false,
        }
    }

    /// Ends the connection: HTTP/2 says GOAWAY, HTTP/1.1 closes after the answers it owes.
    pub fn close(&mut self) {
        if let Wire::Http2(h2) = &mut self.wire {
            h2.go_away();
            self.out.push(h2.take_output());
        }
        self.closing = true;
    }
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "server_large_tests.rs"]
mod large_tests;

#[cfg(test)]
#[path = "server_output_tests.rs"]
mod output_tests;
