//! The requests of a connection of HTTP/2 whose body passes its limit, for a server that says how much of each one it takes.
//! Until then the client gets no more window for the stream, so the server keeps at most the limit and one window.

use super::{CONTENT_TOO_LARGE, Connection, Event, Stream, flag, frame, kind};
use crate::early::Early;
use crate::hpack::Field;
use crate::http1::Request;

/// What the server has said of a body past its limit.
#[derive(Debug, Default)]
pub(super) struct Large {
    /// The most bytes that it takes; none before it says so.
    allowed: Option<usize>,
    /// The window that the client does not have back.
    held: u32,
    /// The client waits for a `100` before it sends the body.
    continues: bool,
    /// The server takes it in parts, and the client has the window of each one back when the server has it.
    in_parts: bool,
    /// The bytes that the server has taken.
    taken: usize,
}

impl Large {
    pub(super) fn of(continues: bool) -> Large {
        Large { continues, ..Large::default() }
    }

    pub(super) fn is_waiting(&self) -> bool {
        self.allowed.is_none()
    }

    /// Whether the client waits for the window of what it sends.
    pub(super) fn holds(&self) -> bool {
        self.in_parts || self.is_waiting()
    }

    /// The most bytes that the server may have without taking them; none while the window is what limits them.
    pub(super) fn most(&self) -> Option<usize> {
        self.allowed.map(|allowed| allowed - self.taken)
    }

    /// The bytes that the server has taken.
    pub(super) fn taken(&self) -> usize {
        self.taken
    }

    pub(super) fn hold(&mut self, window: u32) {
        self.held = self.held.saturating_add(window);
    }
}

/// The event of a request whose body passes its limit.
pub(super) fn begun(stream: u32, request: &Request) -> Event {
    let Request { method, target, headers, .. } = request;
    let (method, target, headers) = (method.clone(), target.clone(), headers.clone());
    Event::Large { stream, request: Request { method, target, headers, body: Vec::new() } }
}

impl Stream {
    /// Drops the request and what comes of it: its client gets `status`.
    pub(super) fn refuse(&mut self, stream: u32, status: u16) -> Event {
        self.refused = true;
        self.request = None;
        if self.large.is_some() {
            Event::Body { stream, body: Err(status) }
        } else {
            Event::Refused { stream, status }
        }
    }
}

impl Connection {
    /// Gives the server the requests whose body passes its limit, instead of refusing them.
    pub fn hold_large(&mut self) {
        self.holds_large = true;
    }

    /// Gives the server the requests of `early` before their body, as the large ones, when it gets those.
    pub fn hold_early(&mut self, early: Early) {
        self.before_body = early;
    }

    /// Takes up to `max_body` bytes of the body of `stream`, which came as [`Event::Large`]. Gives it if it is here, and
    /// [`Connection::feed`] does later.
    pub fn allow(&mut self, stream: u32, max_body: usize) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(s) = self.streams.get_mut(&stream) else {
            return events;
        };
        let here = s.request.as_ref().map_or(0, |request| request.body.len());
        let known = s.content_length.unwrap_or(0).max(here);
        let Some(large) = s.large.as_mut().filter(|large| large.is_waiting()) else {
            return events;
        };
        large.allowed = Some(max_body);
        let held = if large.in_parts { 0 } else { std::mem::take(&mut large.held) };
        let continues = large.continues;
        if known > max_body {
            events.push(s.refuse(stream, CONTENT_TOO_LARGE));
        } else if s.remote_done {
            self.complete(stream, &mut events);
        } else {
            if continues && here == 0 {
                self.send_continue(stream);
            }
            if held > 0 {
                frame(&mut self.out, kind::WINDOW_UPDATE, 0, stream, &held.to_be_bytes());
            }
        }
        events
    }

    /// Says that the server takes the body of `stream`, which came as [`Event::Large`], in parts.
    pub(crate) fn hold_parts(&mut self, stream: u32) {
        if let Some(large) = self.streams.get_mut(&stream).and_then(|s| s.large.as_mut()) {
            large.in_parts = true;
        }
    }

    /// Takes what is here of the body of `stream`, which goes on, and gives its client the window of it.
    pub(crate) fn take_part(&mut self, stream: u32) -> Vec<u8> {
        let Some(s) = self.streams.get_mut(&stream) else {
            return Vec::new();
        };
        let large = s.large.as_mut().filter(|large| large.in_parts && !large.is_waiting());
        let (Some(large), Some(request)) = (large, s.request.as_mut()) else {
            return Vec::new();
        };
        let part = std::mem::take(&mut request.body);
        large.taken += part.len();
        let held = std::mem::take(&mut large.held);
        if held > 0 {
            frame(&mut self.out, kind::WINDOW_UPDATE, 0, stream, &held.to_be_bytes());
        }
        part
    }

    /// Tells the client of `stream` to send the body.
    pub(super) fn send_continue(&mut self, stream: u32) {
        let block = self.encoder.encode(&[Field::new(":status", "100")]);
        frame(&mut self.out, kind::HEADERS, flag::END_HEADERS, stream, &block);
    }
}
