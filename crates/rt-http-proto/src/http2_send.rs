//! The answers of a connection of HTTP/2: their fields, and their data as the windows of the client
//! allow (RFC 9113, section 5.2).

use super::{Connection, code, flag, frame, kind};
use crate::fields::{Answer, CONTENT_LENGTH};
use crate::hpack::Field;

/// Why an answer cannot be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The stream is not open for sending (unknown, reset, or already ended).
    Closed,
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
        s.bodyless = !answer.has_body;
        // Without the body of a `HEAD` or a 204, a whole answer ends with its fields.
        let end = body == Some(0) || (s.bodyless && body.is_some());
        let mut fields = vec![Field::new(":status", answer.status.to_string())];
        for (n, v) in &answer.fields {
            let name = n.to_ascii_lowercase();
            if name != "upgrade" {
                fields.push(Field::new(name, v.trim_matches([' ', '\t'])));
            }
        }
        if let Some(length) = answer.length {
            fields.push(Field::new(CONTENT_LENGTH, length));
        }
        let block = self.encoder.encode(&fields);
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
        if end {
            self.finish(stream);
        }
        Ok(())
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

    /// Writes the data the windows allow.
    pub(super) fn flush(&mut self) {
        let ids: Vec<u32> = self.streams.keys().copied().collect();
        for id in ids {
            let max = i64::from(self.peer_frame_size);
            let mut done = false;
            if let Some(s) = self.streams.get_mut(&id) {
                while !s.pending.is_empty() {
                    let n = max.min(s.send_window).min(self.send_window);
                    if n <= 0 {
                        break;
                    }
                    // A frame is at most 2^24 bytes, so the count fits both types.
                    let pending = i64::try_from(s.pending.len()).unwrap_or(i64::MAX);
                    let n = n.min(pending);
                    let chunk: Vec<u8> =
                        s.pending.drain(..usize::try_from(n).unwrap_or(0)).collect();
                    s.send_window -= n;
                    self.send_window -= n;
                    let last = s.pending.is_empty() && s.end_after;
                    let f = if last { flag::END_STREAM } else { 0 };
                    frame(&mut self.out, kind::DATA, f, id, &chunk);
                    done = last;
                }
                if s.pending.is_empty() && s.end_after && !done && !s.local_done {
                    frame(&mut self.out, kind::DATA, flag::END_STREAM, id, &[]);
                    done = true;
                }
            }
            if done {
                self.finish(id);
            }
        }
    }
}
