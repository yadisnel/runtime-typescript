//! The answers of a connection of HTTP/2: their fields, and their data as the windows of the client
//! allow (RFC 9113, section 5.2).

use super::priority::PRIORITY;
use super::{Connection, Stall, Stream, code, flag, frame, kind};
use crate::fields::{Answer, CONTENT_LENGTH, bytes_of_text};
use crate::hpack::Field;

/// Why an answer cannot be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The stream is not open for sending (unknown, reset, or already ended).
    Closed,
}

impl Stream {
    /// Whether data waits that its own window lets go.
    pub(super) fn waits_for_connection(&self) -> bool {
        !self.pending.is_empty() && self.send_window > 0
    }
}

impl Connection {
    /// Sends the status and fields of the answer on `stream`; with `end`, the answer has no
    /// body. Field names go in lower case, and the fields that are not valid, those of the connections of
    /// HTTP/1.1 and `content-length` are left out.
    ///
    /// # Errors
    ///
    /// [`SendError::Closed`] when the stream is not open for sending or its fields were sent.
    pub fn send_headers(
        &mut self,
        stream: u32,
        status: u16,
        headers: &[(String, String)],
        end: bool,
    ) -> Result<(), SendError> {
        self.write_headers(stream, status, headers, end.then_some(0))
    }

    /// Sends the fields of an answer with a body of `body` bytes, or of a length not known yet.
    fn write_headers(
        &mut self,
        stream: u32,
        status: u16,
        headers: &[(String, String)],
        body: Option<usize>,
    ) -> Result<(), SendError> {
        let open = self.streams.get_mut(&stream).filter(|s| !s.local_done && !s.answered);
        let s = open.ok_or(SendError::Closed)?;
        let answer = Answer::new(status, headers, s.head, body);
        s.answered = true;
        for (_, value) in headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case(PRIORITY)) {
            s.priority = s.priority.with(value);
        }
        s.bodyless = !answer.has_body;
        // Without the body of a `HEAD` or a 204, a whole answer ends with its fields.
        let end = body == Some(0) || (s.bodyless && body.is_some());
        let mut fields = vec![Field::new(":status", answer.status.to_string())];
        for (n, v) in &answer.fields {
            let name = n.to_ascii_lowercase();
            if name != "upgrade" {
                let value = v.trim_matches([' ', '\t']).to_owned();
                fields.push(Field::new(name, bytes_of_text(value)));
            }
        }
        if let Some(length) = answer.length {
            fields.push(Field::new(CONTENT_LENGTH, length));
        }
        self.write_fields(stream, &fields, end);
        if end {
            self.finish(stream);
        }
        Ok(())
    }

    /// Sends the values `links` of the field `name` of a `103`, before the answer on `stream` (RFC 8297).
    pub(crate) fn hint(&mut self, stream: u32, name: &str, links: &[&str]) {
        if self.streams.get(&stream).is_some_and(|s| !s.local_done && !s.answered) {
            let status = Field::new(":status", "103");
            let links =
                links.iter().map(|link| Field::new(name, bytes_of_text((*link).to_owned())));
            let fields: Vec<Field> = std::iter::once(status).chain(links).collect();
            self.write_fields(stream, &fields, false);
        }
    }

    /// Writes `fields`, in as many frames as the client needs; with `end`, nothing goes after them.
    fn write_fields(&mut self, stream: u32, fields: &[Field], end: bool) {
        let block = self.encoder.encode(fields);
        let max = self.peer_frame_size as usize;
        let mut chunks = block.chunks(max).peekable();
        let mut first = true;
        let end_flag = if end { flag::END_STREAM } else { 0 };
        loop {
            let chunk = chunks.next().unwrap_or(&[]);
            let last = chunks.peek().is_none();
            let headers_end = if last { flag::END_HEADERS } else { 0 };
            if first {
                frame(&mut self.out, kind::HEADERS, end_flag | headers_end, stream, chunk);
                first = false;
            } else {
                frame(&mut self.out, kind::CONTINUATION, headers_end, stream, chunk);
            }
            if last {
                break;
            }
        }
    }

    /// Sends `data` of the body of the answer on `stream`, as the windows allow; with `end`, the
    /// answer ends after it. The data of an answer without body (to a `HEAD`, or a 204) is dropped.
    ///
    /// # Errors
    ///
    /// [`SendError::Closed`] when the stream is not open for sending or its fields were not sent.
    pub fn send_data(&mut self, stream: u32, data: &[u8], end: bool) -> Result<(), SendError> {
        let Some(s) = self.streams.get_mut(&stream).filter(|s| s.answered && !s.end_after) else {
            return Err(SendError::Closed);
        };
        if !s.bodyless {
            s.pending.extend(data);
        }
        s.end_after = end;
        self.flush();
        Ok(())
    }

    /// A whole answer: status, fields and body.
    ///
    /// # Errors
    ///
    /// [`SendError::Closed`] when the stream is not open for sending.
    pub fn respond(
        &mut self,
        stream: u32,
        status: u16,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<(), SendError> {
        self.write_headers(stream, status, headers, Some(body.len()))?;
        if self.streams.get(&stream).is_some_and(|s| !s.local_done) {
            self.send_data(stream, body, true)?;
        }
        Ok(())
    }

    /// Sends the fields of an answer whose body has `length` bytes that come later; whether there is a body to send.
    pub(crate) fn start_whole(
        &mut self,
        stream: u32,
        status: u16,
        headers: &[(String, String)],
        length: usize,
    ) -> Result<bool, SendError> {
        self.write_headers(stream, status, headers, Some(length))?;
        Ok(self.is_sending(stream))
    }

    /// Whether the answer of `stream` has not ended.
    pub(crate) fn is_sending(&self, stream: u32) -> bool {
        self.streams.get(&stream).is_some_and(|s| !s.local_done)
    }

    /// Whether the answer of `stream` has a body that has not ended.
    pub(crate) fn takes_body(&self, stream: u32) -> bool {
        self.streams.get(&stream).is_some_and(|s| !s.local_done && !s.bodyless)
    }

    /// Resets `stream`, whose answer the server cannot end.
    pub(crate) fn cut(&mut self, stream: u32) {
        if self.is_sending(stream) {
            self.end_with(stream, code::INTERNAL_ERROR, &mut Vec::new());
        }
    }

    /// Bytes the answer of `stream` still holds back for want of window.
    #[must_use]
    pub fn pending(&self, stream: u32) -> usize {
        self.streams.get(&stream).map_or(0, |s| s.pending.len())
    }

    /// The server's side of `stream` ended: once the client's has too, it goes; if the client
    /// is still sending, it is told to stop (RFC 9113, section 8.1).
    fn finish(&mut self, stream: u32) {
        let Some(s) = self.streams.get_mut(&stream) else {
            return;
        };
        s.local_done = true;
        let whole = s.remote_done;
        if !whole {
            frame(&mut self.out, kind::RST_STREAM, 0, stream, &code::NO_ERROR.to_be_bytes());
        }
        self.close(stream, !whole);
    }

    /// Writes the data that the windows allow, the most urgent first (RFC 9218, section 10).
    pub(super) fn flush(&mut self) {
        let now = self.now_ms();
        for (whole, mut shared) in self.turns() {
            for id in whole {
                while self.send_frame(id) {}
            }
            while let Some(id) = shared.pop_front() {
                if self.send_frame(id) {
                    self.last_turn = id;
                    shared.push_back(id);
                }
            }
        }
        if self.streams.values().any(Stream::waits_for_connection) {
            self.stall.begin(now);
        } else {
            self.stall = Stall::default();
        }
    }

    /// Writes one frame of the data of `id`; whether more of it may go.
    fn send_frame(&mut self, id: u32) -> bool {
        let (now, max) = (self.now_ms(), i64::from(self.peer_frame_size));
        let Some(s) = self.streams.get_mut(&id) else {
            return false;
        };
        // A frame is at most 2^24 bytes, so the count fits both types.
        let waiting = i64::try_from(s.pending.len()).unwrap_or(i64::MAX);
        let size = max.min(s.send_window).min(self.send_window).min(waiting).max(0);
        if size == 0 && waiting > 0 {
            if s.waits_for_connection() {
                s.stall = Stall::default();
            } else {
                s.stall.begin(now);
            }
            return false;
        }
        if waiting == 0 && !s.end_after {
            return false;
        }
        let chunk: Vec<u8> = s.pending.drain(..usize::try_from(size).unwrap_or(0)).collect();
        s.send_window -= size;
        self.send_window -= size;
        s.stall.send(chunk.len());
        self.stall.send(chunk.len());
        if s.pending.is_empty() {
            s.stall = Stall::default();
        }
        let (is_empty, is_last) = (s.pending.is_empty(), s.pending.is_empty() && s.end_after);
        frame(&mut self.out, kind::DATA, if is_last { flag::END_STREAM } else { 0 }, id, &chunk);
        self.budget.sent_data();
        if is_last {
            self.finish(id);
        }
        !is_empty
    }
}
