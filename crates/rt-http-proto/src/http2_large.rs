//! The requests of a connection of HTTP/2 whose body passes its limit, for a server that says how much of each one it takes.
//! Until then the client gets no more window for the stream, so the server keeps at most the limit and one window.

use super::{CONTENT_TOO_LARGE, Connection, Event, Stream, flag, frame, kind};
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
}

impl Large {
    pub(super) fn of(continues: bool) -> Large {
        Large { continues, ..Large::default() }
    }

    pub(super) fn is_waiting(&self) -> bool {
        self.allowed.is_none()
    }

    /// The most bytes that the body has; none while the window is what limits it.
    pub(super) fn most(&self) -> Option<usize> {
        self.allowed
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
        let (held, continues) = (std::mem::take(&mut large.held), large.continues);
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

    /// Tells the client of `stream` to send the body.
    pub(super) fn send_continue(&mut self, stream: u32) {
        let block = self.encoder.encode(&[Field::new(":status", "100")]);
        frame(&mut self.out, kind::HEADERS, flag::END_HEADERS, stream, &block);
    }
}
