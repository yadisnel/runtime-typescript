//! HTTP/2 of a server (RFC 9113) without I/O: the connection preface, the
//! frames, the streams of the requests and their flow control, with the fields compressed by
//! HPACK ([`crate::hpack`]). Bytes go in with [`Connection::feed`], which gives the requests
//! whole, and the answers come out of [`Connection::take_output`]. TLS chooses `h2` with ALPN
//! ([`ALPN_H2`]); without TLS a client starts with the preface (prior knowledge).

use std::collections::{BTreeMap, VecDeque};

use crate::early::Early;
use crate::fields::{HEAD, lists};
use crate::hpack::{self, Field, HpackError};
use crate::http1::{MAX_FIELDS, Request};
use crate::server1::{MAX_REQUEST_BODY, MAX_REQUEST_HEAD};

/// The ALPN name of HTTP/2 over TLS (RFC 9113, section 3.2).
pub const ALPN_H2: &[u8] = b"h2";
/// The ALPN name of HTTP/1.1.
pub const ALPN_HTTP11: &[u8] = b"http/1.1";
/// The client's connection preface (RFC 9113, section 3.4).
pub const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// The ALPN protocols of the HTTP port, in order of preference.
#[must_use]
pub fn server_alpn() -> Vec<Vec<u8>> {
    vec![ALPN_H2.to_vec(), ALPN_HTTP11.to_vec()]
}

/// The protocol of a connection of the HTTP port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    /// HTTP/1.1 ([`crate::server1`]).
    Http1,
    /// HTTP/2 ([`Connection`]).
    Http2,
}

/// The protocol TLS agreed by ALPN: `h2`, or HTTP/1.1 for anything else and without ALPN
/// (RFC 9113, section 3.2).
#[must_use]
pub fn negotiated(alpn: Option<&[u8]>) -> Protocol {
    if alpn == Some(ALPN_H2) { Protocol::Http2 } else { Protocol::Http1 }
}

/// The protocol of a connection without TLS from its first bytes: HTTP/2 when they open with the
/// preface (prior knowledge, RFC 9113 section 3.3); `None` while they could still be it.
#[must_use]
pub fn sniff(first: &[u8]) -> Option<Protocol> {
    let n = first.len().min(PREFACE.len());
    if first[..n] != PREFACE[..n] {
        return Some(Protocol::Http1);
    }
    (n == PREFACE.len()).then_some(Protocol::Http2)
}

#[path = "http2_abuse.rs"]
mod abuse;
#[path = "http2_control.rs"]
mod control;
#[path = "http2_large.rs"]
mod large;
#[path = "http2_priority.rs"]
mod priority;
#[path = "http2_send.rs"]
mod send;

pub use self::abuse::{Abuse, Rates};
use self::abuse::{Budget, Stall};
use self::priority::Priority;

pub use self::send::SendError;
use crate::http2_frames::{Frame, check_trailers, frame, request_of, u32_at};
pub use crate::http2_frames::{code, flag, kind, setting};

/// The bytes of a frame header.
pub const FRAME_HEADER: usize = 9;
/// The smallest and default `SETTINGS_MAX_FRAME_SIZE`.
pub const DEFAULT_FRAME_SIZE: u32 = 16_384;
/// The largest `SETTINGS_MAX_FRAME_SIZE`.
pub(crate) const LARGEST_FRAME_SIZE: u32 = (1 << 24) - 1;
/// The window of a connection and of a stream before any setting (RFC 9113, section 6.9.2).
pub const DEFAULT_WINDOW: u32 = 65_535;
/// The largest flow-control window.
pub(crate) const MAX_WINDOW: i64 = (1 << 31) - 1;
/// The table of HPACK before any setting (RFC 9113, section 6.5.2).
pub(crate) const DEFAULT_TABLE: u32 = 4_096;
/// How many of the last streams that closed the connection remembers: frames of their client may be on
/// the way.
const CLOSED_KEPT: usize = 256;
/// The status of the answer to a body past its limit.
const CONTENT_TOO_LARGE: u16 = 413;

/// What the server announces and enforces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Streams a client may have open at once.
    pub max_concurrent_streams: u32,
    /// The window of each stream the client sends on.
    pub initial_window: u32,
    /// The largest frame the server reads.
    pub max_frame_size: u32,
    /// The largest list of fields of a request (`SETTINGS_MAX_HEADER_LIST_SIZE`).
    pub max_header_list: u32,
    /// The largest body of a request.
    pub max_body: usize,
    /// The most fields of a request.
    pub max_fields: usize,
    /// The largest table of HPACK that the client may use (`SETTINGS_HEADER_TABLE_SIZE`).
    pub header_table: u32,
    /// The frames that the client may send in a second.
    pub rates: Rates,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            max_concurrent_streams: 100,
            initial_window: 1 << 20,
            max_frame_size: DEFAULT_FRAME_SIZE,
            max_header_list: u32::try_from(MAX_REQUEST_HEAD).unwrap_or(u32::MAX),
            max_body: MAX_REQUEST_BODY,
            max_fields: MAX_FIELDS,
            header_table: DEFAULT_TABLE,
            rates: Rates::default(),
        }
    }
}

/// What a connection gives its server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A whole request on `stream`, with its `:authority` as the field `host`.
    Request {
        /// The stream that answers it.
        stream: u32,
        /// The request.
        request: Request,
    },
    /// A request the server answers with `status` without running it (`413` for a body past
    /// its limit, `431` for fields past theirs).
    Refused {
        /// The stream.
        stream: u32,
        /// The status of the answer.
        status: u16,
    },
    /// A request on `stream` whose body passes its limit, without the body: its client waits for [`Connection::allow`]
    /// or for an answer. It comes only after [`Connection::hold_large`].
    Large {
        /// The stream that answers it.
        stream: u32,
        /// The request.
        request: Request,
    },
    /// The body of the request of `stream`, which came as [`Event::Large`], or the status of the answer that its client
    /// gets instead.
    Body {
        /// The stream.
        stream: u32,
        /// The bytes, or the status.
        body: Result<Vec<u8>, u16>,
    },
    /// The client reset `stream` with `code`, or broke it and the server did: what runs for it stops.
    Reset {
        /// The stream.
        stream: u32,
        /// The error code.
        code: u32,
    },
    /// The client goes away: the connection closes after the answers it owes.
    GoAway {
        /// The error code.
        code: u32,
    },
    /// The connection failed with `code`; a GOAWAY is in the output and nothing more is read.
    Failed {
        /// The error code.
        code: u32,
    },
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact of RFC 9113's stream states"
)]
#[derive(Debug, Default)]
struct Stream {
    /// The client ended its side.
    remote_done: bool,
    /// The server sent its last frame (or queued it).
    local_done: bool,
    /// The fields arrived, and the body is arriving.
    request: Option<Request>,
    /// The request was given to the server.
    handed: bool,
    /// It was a `HEAD`.
    head: bool,
    /// The fields of the answer were sent.
    answered: bool,
    /// The answer has no body: what the server sends of it is dropped.
    bodyless: bool,
    /// The announced length of the body.
    content_length: Option<usize>,
    /// What the server has said of a body past its limit.
    large: Option<large::Large>,
    /// The client sent more than the limit: the rest is dropped.
    refused: bool,
    /// What the server may still send on it.
    send_window: i64,
    /// Data waiting for window, and whether the stream ends after it.
    pending: VecDeque<u8>,
    end_after: bool,
    /// The wait of that data for the window of the stream.
    stall: Stall,
    priority: Priority,
}

/// A connection error: the code of its GOAWAY.
type ConnError = u32;

/// One HTTP/2 connection of a server.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact of the connection (preface, settings, GOAWAY)"
)]
#[derive(Debug)]
pub struct Connection {
    settings: Settings,
    /// Whether a body past its limit waits for the server to take it.
    holds_large: bool,
    /// The requests whose body waits too, whatever its length.
    before_body: Early,
    buf: Vec<u8>,
    preface: bool,
    got_settings: bool,
    decoder: hpack::Decoder,
    encoder: hpack::Encoder,
    peer_window: u32,
    peer_frame_size: u32,
    send_window: i64,
    recv_window: i64,
    streams: BTreeMap<u32, Stream>,
    last_stream: u32,
    /// The header block that goes on in CONTINUATION frames.
    continuing: Option<Unfinished>,
    out: Vec<u8>,
    failed: bool,
    peer_away: bool,
    /// The last stream the server said it would answer, once it said goodbye.
    away: Option<u32>,
    /// The last streams that closed, and whether the server reset them.
    closed: VecDeque<(u32, bool)>,
    budget: Budget,
    /// The wait of the streams for the window of the connection.
    stall: Stall,
    /// The priorities of streams that have not come.
    early: VecDeque<(u32, Priority)>,
    /// The last stream that had its turn among those that share the window.
    last_turn: u32,
}

/// A stream that broke: the code of its reset.
struct StreamError(u32);

/// The HEADERS frame of a header block.
#[derive(Clone, Copy, Debug)]
struct List {
    stream: u32,
    /// The client ends its side of the stream with it.
    end: bool,
    /// The stream says it depends on itself.
    self_dependent: bool,
}

/// A header block without its end.
#[derive(Debug)]
struct Unfinished {
    list: List,
    block: Vec<u8>,
    frames: usize,
}

impl Connection {
    /// A connection whose server announces `settings`; its SETTINGS frame is already in the
    /// output.
    #[must_use]
    pub fn new(settings: Settings) -> Connection {
        let mut c = Connection {
            settings,
            buf: Vec::new(),
            preface: false,
            got_settings: false,
            holds_large: false,
            before_body: Early::default(),
            decoder: hpack::Decoder::new(
                usize::try_from(settings.header_table).unwrap_or(usize::MAX),
                usize::try_from(settings.max_header_list).unwrap_or(usize::MAX),
            ),
            encoder: hpack::Encoder::new(),
            peer_window: DEFAULT_WINDOW,
            peer_frame_size: DEFAULT_FRAME_SIZE,
            send_window: i64::from(DEFAULT_WINDOW),
            recv_window: i64::from(DEFAULT_WINDOW),
            streams: BTreeMap::new(),
            last_stream: 0,
            continuing: None,
            out: Vec::new(),
            failed: false,
            peer_away: false,
            away: None,
            closed: VecDeque::new(),
            budget: Budget::new(settings.rates),
            stall: Stall::default(),
            early: VecDeque::new(),
            last_turn: 0,
        };
        let mut p = Vec::new();
        for (id, v) in [
            (setting::MAX_CONCURRENT_STREAMS, settings.max_concurrent_streams),
            (setting::INITIAL_WINDOW_SIZE, settings.initial_window),
            (setting::MAX_FRAME_SIZE, settings.max_frame_size),
            (setting::MAX_HEADER_LIST_SIZE, settings.max_header_list),
            (setting::HEADER_TABLE_SIZE, settings.header_table),
            (setting::ENABLE_PUSH, 0),
            (setting::NO_RFC7540_PRIORITIES, 1),
        ] {
            p.extend_from_slice(&id.to_be_bytes());
            p.extend_from_slice(&v.to_be_bytes());
        }
        frame(&mut c.out, kind::SETTINGS, 0, 0, &p);
        // The connection's window grows to the stream window the server announces.
        let more = settings.initial_window.saturating_sub(DEFAULT_WINDOW);
        if more > 0 {
            frame(&mut c.out, kind::WINDOW_UPDATE, 0, 0, &more.to_be_bytes());
            c.recv_window += i64::from(more);
        }
        c
    }

    /// Whether the connection failed or both sides are done: the socket may close once the
    /// output is written.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.failed || ((self.peer_away || self.away.is_some()) && self.streams.is_empty())
    }

    /// The bytes to write.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// Takes `bytes` from the client; what they complete.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        if self.failed {
            return events;
        }
        self.buf.extend_from_slice(bytes);
        if let Err(code) = self.read_frames(&mut events) {
            self.fail(code);
            events.push(Event::Failed { code });
        }
        events
    }

    /// Whether the client has begun to say something it has not ended: its preface or a list of fields.
    #[must_use]
    pub fn in_head(&self) -> bool {
        !self.failed && (!self.preface || self.continuing.is_some())
    }

    /// Whether no stream is open and none is being opened.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.streams.is_empty() && self.continuing.is_none() && self.buf.is_empty()
    }

    /// Says goodbye once, when the client has opened a stream: the last ones that it opened are answered.
    pub(crate) fn go_away_after_a_stream(&mut self) {
        if self.away.is_none() && self.last_stream != 0 {
            self.go_away();
        }
    }

    fn write_go_away(&mut self, code: u32) {
        let last = *self.away.get_or_insert(self.last_stream);
        let mut p = last.to_be_bytes().to_vec();
        p.extend_from_slice(&code.to_be_bytes());
        frame(&mut self.out, kind::GOAWAY, 0, 0, &p);
    }

    fn fail(&mut self, code: u32) {
        self.write_go_away(code);
        self.failed = true;
        self.buf = Vec::new();
    }

    /// Says goodbye: the streams the client opens from now on are ignored, and the open ones finish.
    pub fn go_away(&mut self) {
        self.write_go_away(code::NO_ERROR);
    }

    fn read_frames(&mut self, events: &mut Vec<Event>) -> Result<(), ConnError> {
        if !self.preface {
            let n = self.buf.len().min(PREFACE.len());
            if self.buf[..n] != PREFACE[..n] {
                return Err(code::PROTOCOL_ERROR);
            }
            if n < PREFACE.len() {
                return Ok(());
            }
            self.buf.drain(..PREFACE.len());
            self.preface = true;
        }
        let buf = std::mem::take(&mut self.buf);
        let mut at = 0;
        while let Some((read, length)) = Frame::read(&buf[at..], self.settings.max_frame_size)? {
            at += length;
            self.on_frame(&read, events)?;
        }
        self.buf = buf;
        self.buf.drain(..at);
        Ok(())
    }

    fn on_frame(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), ConnError> {
        if !self.got_settings && f.kind != kind::SETTINGS {
            return Err(code::PROTOCOL_ERROR);
        }
        if let Some(u) = &self.continuing
            && (f.kind != kind::CONTINUATION || f.stream != u.list.stream)
        {
            return Err(code::PROTOCOL_ERROR);
        }
        self.count(f);
        self.act_on(f, events)?;
        if self.budget.abuse.is_some() { Err(code::ENHANCE_YOUR_CALM) } else { Ok(()) }
    }

    /// Takes from the budget of the client what `f` costs.
    fn count(&mut self, f: &Frame<'_>) {
        self.budget.spend(match f.kind {
            kind::DATA
                if f.flags & flag::END_STREAM == 0 && f.unpadded().is_ok_and(<[u8]>::is_empty) =>
            {
                Abuse::Others
            }
            kind::DATA | kind::HEADERS | kind::RST_STREAM | kind::CONTINUATION => return,
            kind::SETTINGS => Abuse::Settings,
            kind::PING => Abuse::Pings,
            kind::WINDOW_UPDATE => Abuse::WindowUpdates,
            _ => Abuse::Others,
        });
    }

    fn act_on(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), ConnError> {
        match f.kind {
            kind::DATA => self.on_data(f, events),
            kind::HEADERS => self.on_headers(f, events),
            kind::PRIORITY => self.on_priority(f, events),
            kind::RST_STREAM => self.on_reset(f, events),
            kind::SETTINGS => self.on_settings(f),
            kind::PING => self.on_ping(f),
            kind::GOAWAY => {
                if f.stream != 0 {
                    return Err(code::PROTOCOL_ERROR);
                }
                if f.payload.len() < 8 {
                    return Err(code::FRAME_SIZE_ERROR);
                }
                self.peer_away = true;
                events.push(Event::GoAway { code: u32_at(&f.payload[4..8]) });
                Ok(())
            }
            kind::WINDOW_UPDATE => self.on_window_update(f, events),
            kind::CONTINUATION => self.on_continuation(f, events),
            // A client never pushes (RFC 9113, section 8.4).
            kind::PUSH_PROMISE => Err(code::PROTOCOL_ERROR),
            kind::PRIORITY_UPDATE => self.on_priority_update(f),
            // Unknown types are ignored (section 4.1).
            _ => Ok(()),
        }
    }

    /// Forgets `stream`, which closed.
    fn close(&mut self, stream: u32, reset_here: bool) -> Option<Stream> {
        if self.closed.len() == CLOSED_KEPT {
            self.closed.pop_front();
        }
        self.closed.push_back((stream, reset_here));
        self.streams.remove(&stream)
    }

    /// Resets `stream` for an error of its client.
    fn reset(&mut self, stream: u32, code: u32, events: &mut Vec<Event>) {
        self.budget.spend(Abuse::Resets);
        self.end_with(stream, code, events);
    }

    /// Resets `stream`, and tells the server when a request of it was running.
    fn end_with(&mut self, stream: u32, code: u32, events: &mut Vec<Event>) {
        frame(&mut self.out, kind::RST_STREAM, 0, stream, &code.to_be_bytes());
        if self.close(stream, true).is_some_and(|s| s.handed && !s.local_done) {
            events.push(Event::Reset { stream, code });
        }
    }

    /// Whether the server reset `stream`, one of the last that closed: the client may not know yet, and
    /// its frames are ignored (RFC 9113, section 5.1).
    fn was_reset_here(&self, stream: u32) -> bool {
        self.closed.contains(&(stream, true))
    }

    /// The state of a stream the client did not open: idle (a connection error) or closed.
    fn unknown(&self, stream: u32) -> Result<(), ConnError> {
        if stream == 0 || stream > self.last_stream { Err(code::PROTOCOL_ERROR) } else { Ok(()) }
    }

    fn on_data(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), ConnError> {
        // A payload above u32::MAX is above any window, so it is refused below.
        let increment = u32::try_from(f.payload.len()).unwrap_or(u32::MAX);
        let size = i64::from(increment);
        if size > self.recv_window {
            return Err(code::FLOW_CONTROL_ERROR);
        }
        // The window comes back at once: the server reads each body whole.
        if size > 0 {
            frame(&mut self.out, kind::WINDOW_UPDATE, 0, 0, &increment.to_be_bytes());
        }
        let data = f.unpadded()?;
        let (max_body, holds_large) = (self.settings.max_body, self.holds_large);
        let Some(s) = self.streams.get_mut(&f.stream).filter(|s| !s.remote_done) else {
            self.unknown(f.stream)?;
            if !self.was_reset_here(f.stream) {
                self.reset(f.stream, code::STREAM_CLOSED, events);
            }
            return Ok(());
        };
        let end = f.flags & flag::END_STREAM != 0;
        if let Some(large) = s.large.as_mut().filter(|large| large.holds()) {
            large.hold(increment);
        } else if !end && size > 0 {
            frame(&mut self.out, kind::WINDOW_UPDATE, 0, f.stream, &increment.to_be_bytes());
        }
        s.remote_done = end;
        if s.refused {
            return Ok(());
        }
        let Some(req) = s.request.as_mut() else {
            return Ok(());
        };
        if s.large
            .as_ref()
            .map_or(Some(max_body), large::Large::most)
            .is_some_and(|most| req.body.len() + data.len() > most)
        {
            if !holds_large || s.large.is_some() {
                events.push(s.refuse(f.stream, CONTENT_TOO_LARGE));
                return Ok(());
            }
            events.push(large::begun(f.stream, req));
            s.large = Some(large::Large::default());
            s.handed = true;
        }
        req.body.extend_from_slice(data);
        if end {
            self.complete(f.stream, events);
        }
        Ok(())
    }

    /// Hands over the request of `stream`, whose client side ended, if its body has the length
    /// it announced (RFC 9113, section 8.1.1).
    fn complete(&mut self, stream: u32, events: &mut Vec<Event>) {
        let Some(s) = self.streams.get_mut(&stream) else {
            return;
        };
        if s.large.as_ref().is_some_and(large::Large::is_waiting) {
            return;
        }
        let Some(request) = s.request.take() else {
            return;
        };
        let taken = s.large.as_ref().map_or(0, large::Large::taken);
        if s.content_length.is_some_and(|n| n != request.body.len() + taken) {
            self.reset(stream, code::PROTOCOL_ERROR, events);
            return;
        }
        s.handed = true;
        events.push(if s.large.is_some() {
            Event::Body { stream, body: Ok(request.body) }
        } else {
            Event::Request { stream, request }
        });
    }

    fn on_headers(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), ConnError> {
        if f.stream == 0 || f.stream.is_multiple_of(2) {
            return Err(code::PROTOCOL_ERROR);
        }
        let mut block = f.unpadded()?;
        // A stream that depends on itself is a stream error (RFC 7540, section 5.3.1).
        let mut self_dependent = false;
        if f.flags & flag::PRIORITY != 0 {
            if block.len() < 5 {
                return Err(code::FRAME_SIZE_ERROR);
            }
            self_dependent = u32_at(block) & 0x7fff_ffff == f.stream;
            block = &block[5..];
        }
        let end = f.flags & flag::END_STREAM != 0;
        let list = List { stream: f.stream, end, self_dependent };
        if f.flags & flag::END_HEADERS == 0 {
            self.continuing = Some(Unfinished { list, block: block.to_vec(), frames: 1 });
            return Ok(());
        }
        self.on_block(list, block, events)
    }

    fn on_continuation(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), ConnError> {
        let Some(mut unfinished) = self.continuing.take() else {
            return Err(code::PROTOCOL_ERROR);
        };
        unfinished.block.extend_from_slice(f.payload);
        unfinished.frames += 1;
        // A block that never ends is a way to exhaust memory, or the processor with empty frames.
        let max = self.settings.max_header_list as usize * 2;
        if unfinished.block.len() + unfinished.frames * FRAME_HEADER > max {
            self.budget.abuse = Some(Abuse::Continuations);
            return Err(code::ENHANCE_YOUR_CALM);
        }
        if f.flags & flag::END_HEADERS == 0 {
            self.continuing = Some(unfinished);
            return Ok(());
        }
        self.on_block(unfinished.list, &unfinished.block, events)
    }

    /// A whole header block: a new request, or the trailers of one.
    fn on_block(
        &mut self,
        list: List,
        block: &[u8],
        events: &mut Vec<Event>,
    ) -> Result<(), ConnError> {
        // The block is always decoded: the table must follow it even for a refused stream.
        let fields = match self.decoder.decode(block) {
            Ok(fields) => Some(fields),
            Err(HpackError::ListTooLarge) => {
                self.budget.spend_fields();
                None
            }
            Err(error) => {
                self.budget.abuse = Some(Abuse::Fields);
                let is_large = error == HpackError::Expansion;
                return Err(if is_large {
                    code::ENHANCE_YOUR_CALM
                } else {
                    code::COMPRESSION_ERROR
                });
            }
        };
        let stream = list.stream;
        if self.streams.contains_key(&stream) {
            return self.on_trailers(list, &fields.unwrap_or_default(), events);
        }
        if stream <= self.last_stream {
            return match self.closed.iter().find(|(id, _)| *id == stream) {
                Some((_, true)) => Ok(()),
                Some((_, false)) => Err(code::STREAM_CLOSED),
                None => Err(code::PROTOCOL_ERROR),
            };
        }
        self.last_stream = stream;
        if self.away.is_some() {
            self.close(stream, true);
            return Ok(());
        }
        if let Err(StreamError(code)) = self.open(list, fields.as_deref(), events) {
            if fields.is_some() {
                self.reset(stream, code, events);
            } else {
                // Its fields have been counted.
                self.end_with(stream, code, events);
            }
        }
        Ok(())
    }

    /// Trailers: they end the stream, and the server does not read them.
    fn on_trailers(
        &mut self,
        list: List,
        fields: &[Field],
        events: &mut Vec<Event>,
    ) -> Result<(), ConnError> {
        let Some(s) = self.streams.get_mut(&list.stream) else {
            return Ok(());
        };
        if s.remote_done {
            return Err(code::STREAM_CLOSED);
        }
        if !list.end || check_trailers(fields).is_err() {
            self.reset(list.stream, code::PROTOCOL_ERROR, events);
            return Ok(());
        }
        s.remote_done = true;
        if !s.refused {
            self.complete(list.stream, events);
        }
        Ok(())
    }

    /// A new request with `fields`, or with a list of them past its limit.
    fn open(
        &mut self,
        list: List,
        fields: Option<&[Field]>,
        events: &mut Vec<Event>,
    ) -> Result<(), StreamError> {
        let stream = list.stream;
        if list.self_dependent {
            return Err(StreamError(code::PROTOCOL_ERROR));
        }
        if self.streams.len() >= self.settings.max_concurrent_streams as usize {
            return Err(StreamError(code::REFUSED_STREAM));
        }
        let early = self.early_priority(stream);
        let mut s = Stream {
            remote_done: list.end,
            send_window: i64::from(self.peer_window),
            ..Stream::default()
        };
        let refused = match fields.map(request_of) {
            None => Some(431),
            Some(Err(())) => return Err(StreamError(code::PROTOCOL_ERROR)),
            Some(Ok((request, length))) => {
                s.head = request.method == HEAD;
                s.priority = early.unwrap_or_else(|| Priority::of(&request.headers));
                s.content_length = length;
                let continues = !list.end && lists(&request.headers, "expect", "100-continue");
                let many = request.headers.len() > self.settings.max_fields;
                if many {
                    self.budget.spend_fields();
                }
                let large = length.is_some_and(|n| n > self.settings.max_body);
                let refused = many.then_some(431);
                let refused = refused.or((large && !self.holds_large).then_some(CONTENT_TOO_LARGE));
                let is_early = self.holds_large && !list.end && self.before_body.has(&request);
                if (large || is_early) && refused.is_none() {
                    events.push(large::begun(stream, &request));
                    s.large = Some(large::Large::of(continues));
                    s.handed = true;
                } else if continues && refused.is_none() {
                    self.send_continue(stream);
                }
                s.request = Some(request);
                refused
            }
        };
        if let Some(status) = refused {
            s.refused = true;
            s.request = None;
            self.streams.insert(stream, s);
            events.push(Event::Refused { stream, status });
            return Ok(());
        }
        self.streams.insert(stream, s);
        if list.end {
            self.complete(stream, events);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "http2_tests.rs"]
mod tests;
