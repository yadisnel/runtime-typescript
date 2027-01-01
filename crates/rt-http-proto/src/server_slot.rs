//! The answer to one request of HTTP/1.1.

use super::out::Output;
use super::{Response, apart};
use crate::fields::Answer;
use crate::http1::chunk;
use crate::server1::{Asked, encode_head};

/// How far the answer to a request of HTTP/1.1 is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Progress {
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
pub(super) struct Slot {
    pub(super) output: Output,
    pub(super) progress: Progress,
    pub(super) asked: Asked,
    /// The request may change something, so it runs alone (RFC 9112, section 9.3.2).
    pub(super) is_alone: bool,
}

impl Slot {
    pub(super) fn new(asked: Asked) -> Slot {
        Slot { output: Output::default(), progress: Progress::Waiting, asked, is_alone: false }
    }

    /// Writes a whole answer.
    pub(super) fn respond(&mut self, r: Response, reason: &str) {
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
    pub(super) fn start(&mut self, status: u16, headers: &[(String, String)]) {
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
    pub(super) fn stream(&mut self, bytes: &[u8]) {
        match self.progress {
            Progress::Chunks => self.output.push(chunk(bytes)),
            Progress::UntilClose => self.output.push(bytes.to_vec()),
            Progress::Waiting | Progress::NoBody | Progress::Apart(_) | Progress::Done => {}
        }
    }

    /// Ends the body.
    pub(super) fn end(&mut self) {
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
