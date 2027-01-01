//! Server-Sent Events (HTML Living Standard, section 9.2): the events a server
//! writes on a `text/event-stream` answer, with their `id` for `Last-Event-ID`, and a reader of
//! the stream for the clients and the tests.

use std::fmt::{self, Write as _};

/// The media type of an event stream.
pub const EVENT_STREAM: &str = "text/event-stream";
/// The field a client sends to resume after its last event.
pub const LAST_EVENT_ID: &str = "Last-Event-ID";
/// A comment line that keeps the connection busy (a heartbeat).
pub const HEARTBEAT: &[u8] = b": heartbeat\n\n";

/// The mark a stream may begin with, which is not part of its first line.
const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// One event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// Its id: what the client sends back as `Last-Event-ID`.
    pub id: Option<String>,
    /// Its type (`message` when absent).
    pub event: Option<String>,
    /// Its data; each line goes in a `data:` line of its own.
    pub data: String,
    /// The reconnection time the client should use, in milliseconds.
    pub retry: Option<u64>,
}

impl Event {
    /// An event with `data` and nothing else.
    #[must_use]
    pub fn data(data: impl Into<String>) -> Event {
        Event { data: data.into(), ..Event::default() }
    }

    /// The bytes of the event. Line breaks in `id` and `event`, which would end their field,
    /// become spaces.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let one_line = |s: &str| s.replace(['\r', '\n'], " ");
        let mut out = String::new();
        if let Some(e) = &self.event {
            let _ = writeln!(out, "event: {}", one_line(e));
        }
        if let Some(id) = &self.id {
            let _ = writeln!(out, "id: {}", one_line(id).replace('\0', ""));
        }
        if let Some(r) = self.retry {
            let _ = writeln!(out, "retry: {r}");
        }
        // A lone CR ends a line too, and what follows it would be read as another field.
        for line in self.data.replace("\r\n", "\n").split(['\r', '\n']) {
            out.push_str("data: ");
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
        out.into_bytes()
    }
}

/// The most bytes a [`Reader`] keeps of an event that has not ended, by default.
pub const MAX_EVENT: usize = 16 << 20;

/// The most bytes of an id. Each event after it repeats it, and a client sends it in the head of a request. The number
/// is a choice: ids are a number or an identifier, and 4 KiB is half of the longest head that many servers take.
pub const MAX_ID: usize = 4096;

/// An event passed the limit of its [`Reader`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an event of the stream is too large")
    }
}

impl std::error::Error for TooLarge {}

/// Reads the events of a stream that arrives in pieces, as a browser does.
#[derive(Clone, Debug)]
pub struct Reader {
    /// The line that has not ended.
    line: Vec<u8>,
    pending: Event,
    has_data: bool,
    /// The last line ended with a CR: a LF now belongs to it.
    after_cr: bool,
    /// The first line has not been read; it may begin with a byte order mark.
    at_start: bool,
    max_event: usize,
    /// The id of the last event dispatched (what a client would send as `Last-Event-ID`).
    pub last_id: Option<String>,
    /// The last reconnection time the stream gave, in milliseconds, also without an event.
    pub retry: Option<u64>,
}

impl Default for Reader {
    fn default() -> Reader {
        Reader::new(MAX_EVENT)
    }
}

impl Reader {
    /// A reader that keeps at most `max_event` bytes of an event that has not ended.
    #[must_use]
    pub fn new(max_event: usize) -> Reader {
        Reader {
            line: Vec::new(),
            pending: Event::default(),
            has_data: false,
            after_cr: false,
            at_start: true,
            max_event,
            last_id: None,
            retry: None,
        }
    }

    /// Takes `bytes`; the events they complete.
    ///
    /// # Errors
    ///
    /// [`TooLarge`] when an event or its id passes the limit. The stream cannot go on after it.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Event>, TooLarge> {
        let mut events = Vec::new();
        let mut rest = bytes;
        while let Some(first) = rest.first() {
            if std::mem::take(&mut self.after_cr) && *first == b'\n' {
                rest = &rest[1..];
                continue;
            }
            let end = rest.iter().position(|b| matches!(b, b'\n' | b'\r'));
            let part = &rest[..end.unwrap_or(rest.len())];
            if self.line.len() + self.pending.data.len() + part.len() > self.max_event {
                return Err(TooLarge);
            }
            self.line.extend_from_slice(part);
            let Some(end) = end else {
                break;
            };
            self.after_cr = rest[end] == b'\r';
            rest = &rest[end + 1..];
            let line = std::mem::take(&mut self.line);
            let line = String::from_utf8_lossy(&line);
            let start = std::mem::take(&mut self.at_start);
            let text = line.strip_prefix(BYTE_ORDER_MARK).filter(|_| start).unwrap_or(&line);
            events.extend(self.line(text)?);
        }
        Ok(events)
    }

    fn line(&mut self, line: &str) -> Result<Option<Event>, TooLarge> {
        if line.is_empty() {
            let mut e = std::mem::take(&mut self.pending);
            let had = std::mem::take(&mut self.has_data);
            if e.id.is_some() {
                self.last_id.clone_from(&e.id);
            } else {
                e.id.clone_from(&self.last_id);
            }
            return Ok(had.then_some(e));
        }
        // A line that begins with a colon is a comment: its field has no name.
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "data" => {
                if self.has_data {
                    self.pending.data.push('\n');
                }
                self.pending.data.push_str(value);
                self.has_data = true;
            }
            "event" => self.pending.event = Some(value.to_owned()).filter(|v| !v.is_empty()),
            "id" if value.len() > MAX_ID => return Err(TooLarge),
            "id" if !value.contains('\0') => self.pending.id = Some(value.to_owned()),
            "retry" if value.bytes().all(|b| b.is_ascii_digit()) => {
                self.pending.retry = value.parse().ok().or(self.pending.retry);
                self.retry = self.pending.retry.or(self.retry);
            }
            _ => {}
        }
        Ok(None)
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn events_are_written_with_their_fields() {
        let e = Event {
            id: Some("tok\n1".into()),
            event: Some("change".into()),
            data: "a\nb\r".into(),
            retry: Some(5),
        };
        assert_eq!(e.encode(), b"event: change\nid: tok 1\nretry: 5\ndata: a\ndata: b\ndata: \n\n");
        assert_eq!(Event::data("").encode(), b"data: \n\n");
    }

    #[test]
    fn invalid_utf8_reads_as_replacement_characters() {
        // The SSE standard decodes the stream as UTF-8 with U+FFFD for what is not: each invalid
        // byte becomes three, so an event can hold more bytes than the stream had.
        let input = b"data:\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\n\n";
        let events = Reader::default().feed(input).expect("within the limit");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "\u{FFFD}".repeat(10));
        assert!(events[0].data.len() > input.len());
        assert!(events[0].data.len() <= 3 * input.len());
    }

    #[test]
    fn the_reader_gives_back_what_was_written() {
        let events = [
            Event {
                id: Some("1".into()),
                event: Some("change".into()),
                data: "{\"a\":1}\nx".into(),
                retry: None,
            },
            Event::data("plain"),
        ];
        let mut bytes = Vec::new();
        for e in &events {
            bytes.extend(e.encode());
        }
        bytes.extend_from_slice(HEARTBEAT);
        let mut r = Reader::default();
        let mut got = Vec::new();
        for chunk in bytes.chunks(3) {
            got.extend(r.feed(chunk).expect("within the limit"));
        }
        // The second event keeps the last id, as a browser does.
        let mut want = events.to_vec();
        want[1].id = Some("1".into());
        assert_eq!(got, want);
        assert_eq!(r.last_id.as_deref(), Some("1"));
    }

    #[test]
    fn the_reader_takes_every_line_end_and_odd_fields() {
        let mut r = Reader::default();
        let mut feed = |bytes: &[u8]| r.feed(bytes).expect("within the limit");
        // The CR after a line is an empty line, and the LF that comes later belongs to it.
        let got = feed(b"data:x\r\ndata\rretry: 7\nretry: no\nretry: +8\nfoo: 1\nid: a\0b\nid\n\r");
        assert_eq!(
            got,
            [Event { id: Some(String::new()), event: None, data: "x\n".into(), retry: Some(7) }]
        );
        assert_eq!(feed(b"\n"), []);
        // A blank line without data dispatches nothing.
        assert_eq!(feed(b"event: e\n\n"), []);
        assert_eq!(feed(b"\r"), []);
        assert_eq!(
            feed(b"event:\ndata: y\n\n"),
            [Event { id: Some(String::new()), ..Event::data("y") }]
        );
    }

    #[test]
    fn a_byte_order_mark_is_only_at_the_start() {
        let mut r = Reader::default();
        assert_eq!(r.feed(b"\xef\xbb"), Ok(vec![]));
        assert_eq!(r.feed(b"\xbfdata: a\n\n"), Ok(vec![Event::data("a")]));
        assert_eq!(r.feed("\u{FEFF}data: b\n\n".as_bytes()), Ok(vec![]));
    }

    #[test]
    fn a_time_without_an_event_is_kept() {
        let mut r = Reader::default();
        assert_eq!(r.feed(b"retry: 3000\n\nretry\n\n"), Ok(vec![]));
        assert_eq!(r.retry, Some(3000));
    }

    #[test]
    fn an_event_has_a_limit() {
        assert_eq!(Reader::new(8).feed(b"data: ab\n\n"), Ok(vec![Event::data("ab")]));
        assert_eq!(Reader::new(8).feed(b"data: abc"), Err(TooLarge));
        let mut r = Reader::new(8);
        assert_eq!(r.feed(b"data: ab\n"), Ok(vec![]));
        assert_eq!(r.feed(b"data: a"), Err(TooLarge), "the data before counts");
        assert!(!TooLarge.to_string().is_empty());
    }
}
