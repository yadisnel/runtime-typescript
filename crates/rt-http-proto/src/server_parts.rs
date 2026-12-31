//! The bodies past the limit that the server takes in parts. The client waits while nobody takes what has come: in HTTP/1.1
//! the connection does not read, and in HTTP/2 the stream has no more window.

use super::{Conn, Http1, Incoming, Wire};
use crate::early::Early;

/// The bytes of a body in HTTP/1.1 that wait for the server before the connection stops reading.
pub(super) const PART: usize = 64 << 10;

impl Http1 {
    /// Whether what has come of the body in parts is enough until the server takes it.
    pub(super) fn has_part(&self) -> bool {
        self.in_parts && self.reader.arrived() >= PART
    }
}

impl Conn {
    /// Gives the requests of `early` that have a body as [`Incoming::Large`], whatever the length of the body, on a
    /// connection with [`Settings::holds_large`](super::Settings::holds_large).
    pub fn hand_early(&mut self, early: Early) {
        match &mut self.wire {
            Wire::Http1(h1) => h1.reader.hold_early(early.clone()),
            Wire::Http2(h2) => h2.hold_early(early.clone()),
            Wire::Undecided(_) | Wire::Switched(_) => {}
        }
        self.early = early;
    }

    /// Does the same as [`Conn::allow`] for a body that the server takes with [`Conn::take_part`] while it comes. Its
    /// [`Incoming::Body`] has only what the server has not taken.
    pub fn allow_parts(&mut self, id: u32, max_body: usize, now_ms: u64) -> Vec<Incoming> {
        match &mut self.wire {
            Wire::Http1(h1) => h1.in_parts = h1.large == Some(id),
            Wire::Http2(h2) => h2.hold_parts(id),
            Wire::Undecided(_) | Wire::Switched(_) => {}
        }
        self.allow(id, max_body, now_ms)
    }

    /// Takes what has come of the body of the request `id`, for which [`Conn::allow_parts`] asked and which has not ended.
    pub fn take_part(&mut self, id: u32) -> Vec<u8> {
        match &mut self.wire {
            Wire::Http1(h1) if h1.in_parts && h1.large == Some(id) => h1.reader.take_part(),
            Wire::Http2(h2) => {
                let part = h2.take_part(id);
                self.out.push(h2.take_output());
                part
            }
            Wire::Http1(_) | Wire::Undecided(_) | Wire::Switched(_) => Vec::new(),
        }
    }
}
