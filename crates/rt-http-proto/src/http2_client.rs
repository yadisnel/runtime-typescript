//! HTTP/2 of a client (RFC 9113) without I/O: the requests go out with [`Client::request`] and [`Client::send`], the
//! bytes of the server go in with [`Client::feed`], which gives what each answer has as it arrives, and what there is to
//! write comes out of [`Client::take_output`].

use std::collections::{BTreeMap, VecDeque};

use crate::fields::{HEAD, bytes_of_text, is_of_the_connection};
use crate::hpack::{self, Field, HpackError};
use crate::http1::{MAX_FIELDS, MAX_HEAD};
use crate::http2::{
    DEFAULT_FRAME_SIZE, DEFAULT_TABLE, DEFAULT_WINDOW, FRAME_HEADER, LARGEST_FRAME_SIZE,
    MAX_WINDOW, PREFACE,
};
use crate::http2_frames::{
    Frame, Head, check_trailers, code, flag, frame, kind, response_of, setting, u32_at,
};

/// The streams that a client opens before the server says how many it takes (RFC 9113, section 6.5.2).
const STREAMS_AT_FIRST: u32 = 100;
/// The last number of a stream.
const LAST_STREAM: u32 = (1 << 31) - 1;

/// What the client announces and enforces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The bytes of an answer that wait for whoever reads it.
    pub window: u32,
    /// The largest list of fields of an answer.
    pub max_header_list: usize,
    /// The most fields of an answer.
    pub max_fields: usize,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { window: 1 << 20, max_header_list: MAX_HEAD, max_fields: MAX_FIELDS }
    }
}

/// What a connection gives its client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The status and the fields of an answer.
    Head {
        /// The stream of the request.
        stream: u32,
        /// The status.
        status: u16,
        /// The fields, in order.
        headers: Vec<(String, String)>,
    },
    /// Bytes of the body. [`Client::taken`] lets the server send as many again.
    Data {
        /// The stream of the request.
        stream: u32,
        /// The bytes.
        data: Vec<u8>,
    },
    /// The end of the answer.
    End {
        /// The stream of the request.
        stream: u32,
    },
    /// The request ended without its whole answer. With `REFUSED_STREAM` the server did nothing with it, so it may go
    /// again on another connection.
    Reset {
        /// The stream of the request.
        stream: u32,
        /// The error code.
        code: u32,
    },
    /// The connection takes no more requests. Those that go on have their answers.
    GoAway {
        /// The error code.
        code: u32,
    },
    /// The connection failed with `code`, and all its requests with it.
    Failed {
        /// The error code.
        code: u32,
    },
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact of RFC 9113's stream states"
)]
#[derive(Debug)]
struct Stream {
    /// It was a `HEAD`: the length of the answer is not that of its body.
    is_head: bool,
    has_answer: bool,
    /// The length that the answer announced, and what came of it.
    length: Option<usize>,
    received: usize,
    /// The server ended its side.
    remote_done: bool,
    /// The request has gone whole.
    local_done: bool,
    /// What the server may still send.
    receive_window: i64,
    send_window: i64,
    pending: VecDeque<u8>,
    end_after: bool,
}

/// A header block without its end.
#[derive(Debug)]
struct Unfinished {
    stream: u32,
    end: bool,
    block: Vec<u8>,
    frames: usize,
}

/// One HTTP/2 connection of a client.
#[derive(Debug)]
pub struct Client {
    settings: Settings,
    buf: Vec<u8>,
    got_settings: bool,
    decoder: hpack::Decoder,
    encoder: hpack::Encoder,
    peer_streams: u32,
    peer_window: u32,
    peer_frame_size: usize,
    send_window: i64,
    receive_window: i64,
    streams: BTreeMap<u32, Stream>,
    next_stream: u32,
    continuing: Option<Unfinished>,
    out: Vec<u8>,
    is_failed: bool,
    is_away: bool,
}

impl Client {
    /// A connection whose preface and SETTINGS are already in the output.
    #[must_use]
    pub fn new(settings: Settings) -> Client {
        let table = usize::try_from(DEFAULT_TABLE).unwrap_or(usize::MAX);
        let mut client = Client {
            settings,
            buf: Vec::new(),
            got_settings: false,
            decoder: hpack::Decoder::new(table, settings.max_header_list),
            encoder: hpack::Encoder::new(),
            peer_streams: STREAMS_AT_FIRST,
            peer_window: DEFAULT_WINDOW,
            peer_frame_size: DEFAULT_FRAME_SIZE as usize,
            send_window: i64::from(DEFAULT_WINDOW),
            receive_window: i64::from(DEFAULT_WINDOW),
            streams: BTreeMap::new(),
            next_stream: 1,
            continuing: None,
            out: PREFACE.to_vec(),
            is_failed: false,
            is_away: false,
        };
        let mut payload = Vec::new();
        for (id, value) in [
            (setting::ENABLE_PUSH, 0),
            (setting::INITIAL_WINDOW_SIZE, settings.window),
            (
                setting::MAX_HEADER_LIST_SIZE,
                u32::try_from(settings.max_header_list).unwrap_or(u32::MAX),
            ),
        ] {
            payload.extend_from_slice(&id.to_be_bytes());
            payload.extend_from_slice(&value.to_be_bytes());
        }
        frame(&mut client.out, kind::SETTINGS, 0, 0, &payload);
        // The windows of the streams hold back the answers that nobody reads, and that of the connection never does.
        let more = LAST_STREAM - DEFAULT_WINDOW;
        frame(&mut client.out, kind::WINDOW_UPDATE, 0, 0, &more.to_be_bytes());
        client.receive_window += i64::from(more);
        client
    }

    /// Whether the connection takes another request now.
    #[must_use]
    pub fn has_room(&self) -> bool {
        self.is_open() && self.streams.len() < self.peer_streams as usize
    }

    /// Whether the connection may take requests, now or when others end.
    #[must_use]
    pub fn is_open(&self) -> bool {
        !self.is_failed && !self.is_away && self.next_stream <= LAST_STREAM
    }

    /// Whether nothing more will come: the socket may close once the output is written.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.is_failed || (!self.is_open() && self.streams.is_empty())
    }

    /// How many requests wait for the end of their answer.
    #[must_use]
    pub fn running(&self) -> usize {
        self.streams.len()
    }

    /// The bytes to write.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// Sends the head of a request, whose fields have been checked, and gives its stream; `None` when the connection has no
    /// room for it. With `end` it has no body. The fields of a connection of HTTP/1.1 and `host` are left out.
    pub fn request(
        &mut self,
        (method, scheme, authority, path): (&str, &str, &str, &str),
        headers: &[(String, String)],
        end: bool,
    ) -> Option<u32> {
        if !self.has_room() {
            return None;
        }
        let id = self.next_stream;
        self.next_stream += 2;
        let mut fields = vec![
            Field::new(":method", method),
            Field::new(":scheme", scheme),
            Field::new(":authority", authority),
            Field::new(":path", path),
        ];
        for (name, value) in headers {
            let name = name.to_ascii_lowercase();
            let of_http1 = name == "host" || name == "upgrade" || is_of_the_connection(&name);
            // `te` may only say this (section 8.2.2).
            if !of_http1 && (name != "te" || value.eq_ignore_ascii_case("trailers")) {
                let value = value.trim_matches([' ', '\t']).to_owned();
                fields.push(Field::new(name, bytes_of_text(value)));
            }
        }
        self.write_block(id, &fields, end);
        let stream = Stream {
            is_head: method == HEAD,
            has_answer: false,
            length: None,
            received: 0,
            remote_done: false,
            local_done: end,
            receive_window: i64::from(self.settings.window),
            send_window: i64::from(self.peer_window),
            pending: VecDeque::new(),
            end_after: end,
        };
        self.streams.insert(id, stream);
        Some(id)
    }

    fn write_block(&mut self, stream: u32, fields: &[Field], end: bool) {
        let block = self.encoder.encode(fields);
        let count = block.len().div_ceil(self.peer_frame_size);
        for (at, part) in block.chunks(self.peer_frame_size).enumerate() {
            let last = if at + 1 == count { flag::END_HEADERS } else { 0 };
            let end = if end && at == 0 { flag::END_STREAM } else { 0 };
            let kind = if at == 0 { kind::HEADERS } else { kind::CONTINUATION };
            frame(&mut self.out, kind, last | end, stream, part);
        }
    }

    /// Sends bytes of the body of a request, as the server lets; with `end` there are no more. What a request that has ended
    /// sends is dropped.
    pub fn send(&mut self, stream: u32, data: &[u8], end: bool) {
        if let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.end_after) {
            s.pending.extend(data);
            s.end_after = end;
            self.flush();
        }
    }

    /// Bytes of the request of `stream` that wait for the server to take more.
    #[must_use]
    pub fn pending(&self, stream: u32) -> usize {
        self.streams.get(&stream).map_or(0, |s| s.pending.len())
    }

    /// Whether the server still takes bytes of the body of the request of `stream`.
    #[must_use]
    pub fn takes(&self, stream: u32) -> bool {
        self.streams.get(&stream).is_some_and(|s| !s.end_after)
    }

    /// Whoever reads the answer took `count` bytes of it: the server may send as many.
    pub fn taken(&mut self, stream: u32, count: usize) {
        let count = u32::try_from(count).unwrap_or(u32::MAX).min(LAST_STREAM);
        if let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.remote_done && count > 0) {
            s.receive_window += i64::from(count);
            frame(&mut self.out, kind::WINDOW_UPDATE, 0, stream, &count.to_be_bytes());
        }
    }

    /// Ends a request that nobody waits for.
    pub fn cancel(&mut self, stream: u32) {
        if self.streams.contains_key(&stream) {
            self.reset(stream, code::CANCEL);
        }
    }

    /// Takes the bytes of the server, and gives what they complete.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        if self.is_failed {
            return events;
        }
        self.buf.extend_from_slice(bytes);
        if let Err(code) = self.read_frames(&mut events) {
            // A client has no streams of the server to speak of.
            let payload = [0_u32.to_be_bytes(), code.to_be_bytes()].concat();
            frame(&mut self.out, kind::GOAWAY, 0, 0, &payload);
            self.is_failed = true;
            self.streams.clear();
            self.buf = Vec::new();
            events.push(Event::Failed { code });
        }
        events
    }

    fn read_frames(&mut self, events: &mut Vec<Event>) -> Result<(), u32> {
        let buf = std::mem::take(&mut self.buf);
        let mut at = 0;
        while let Some((read, length)) = Frame::read(&buf[at..], DEFAULT_FRAME_SIZE)? {
            at += length;
            self.on_frame(&read, events)?;
        }
        self.buf = buf;
        self.buf.drain(..at);
        Ok(())
    }

    fn on_frame(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), u32> {
        let goes_on = |u: &Unfinished| f.kind == kind::CONTINUATION && f.stream == u.stream;
        if (!self.got_settings && f.kind != kind::SETTINGS)
            || self.continuing.as_ref().is_some_and(|u| !goes_on(u))
        {
            return Err(code::PROTOCOL_ERROR);
        }
        match f.kind {
            kind::DATA => self.on_data(f, events),
            kind::HEADERS => self.on_headers(f, events),
            kind::CONTINUATION => self.on_continuation(f, events),
            kind::RST_STREAM => self.on_reset(f, events),
            kind::SETTINGS => self.on_settings(f),
            kind::PING => self.on_ping(f),
            kind::GOAWAY => self.on_go_away(f, events),
            kind::WINDOW_UPDATE => self.on_window_update(f, events),
            // Pushes were refused in the settings (section 8.4).
            kind::PUSH_PROMISE => Err(code::PROTOCOL_ERROR),
            // Priorities are of no use to a client, and unknown types are ignored (section 4.1).
            _ => Ok(()),
        }
    }

    /// A stream that the client never opened is an error of the connection; one that has ended is not, since its frames may
    /// have been on the way.
    fn check_known(&self, stream: u32) -> Result<(), u32> {
        let is_known = stream % 2 == 1 && stream < self.next_stream;
        if is_known { Ok(()) } else { Err(code::PROTOCOL_ERROR) }
    }

    fn reset(&mut self, stream: u32, code: u32) {
        frame(&mut self.out, kind::RST_STREAM, 0, stream, &code.to_be_bytes());
        self.streams.remove(&stream);
    }

    /// Resets a stream whose server broke the rules.
    fn refuse(&mut self, stream: u32, code: u32, events: &mut Vec<Event>) {
        self.reset(stream, code);
        events.push(Event::Reset { stream, code });
    }

    fn on_data(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), u32> {
        self.check_known(f.stream)?;
        // A frame is at most 2^24 bytes.
        let size = u32::try_from(f.payload.len()).unwrap_or(u32::MAX);
        if i64::from(size) > self.receive_window {
            return Err(code::FLOW_CONTROL_ERROR);
        }
        if size > 0 {
            frame(&mut self.out, kind::WINDOW_UPDATE, 0, 0, &size.to_be_bytes());
        }
        let data = f.unpadded()?;
        let Some(s) = self.streams.get_mut(&f.stream) else { return Ok(()) };
        if s.remote_done || !s.has_answer {
            let code = if s.remote_done { code::STREAM_CLOSED } else { code::PROTOCOL_ERROR };
            self.refuse(f.stream, code, events);
            return Ok(());
        }
        s.receive_window -= i64::from(size);
        if s.receive_window < 0 {
            self.refuse(f.stream, code::FLOW_CONTROL_ERROR, events);
            return Ok(());
        }
        s.received += data.len();
        if s.length.is_some_and(|length| s.received > length) {
            self.refuse(f.stream, code::PROTOCOL_ERROR, events);
            return Ok(());
        }
        if !data.is_empty() {
            events.push(Event::Data { stream: f.stream, data: data.to_vec() });
        }
        // Nobody sees the padding, so nobody gives it back.
        let padding = f.payload.len() - data.len();
        if f.flags & flag::END_STREAM != 0 {
            self.end(f.stream, events);
        } else {
            self.taken(f.stream, padding);
        }
        Ok(())
    }

    /// The server ended its side of `stream`.
    fn end(&mut self, stream: u32, events: &mut Vec<Event>) {
        let Some(s) = self.streams.get_mut(&stream) else { return };
        if s.length.is_some_and(|length| s.received != length) {
            return self.refuse(stream, code::PROTOCOL_ERROR, events);
        }
        s.remote_done = true;
        let is_over = s.local_done;
        events.push(Event::End { stream });
        if is_over {
            self.streams.remove(&stream);
        }
    }

    fn on_headers(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), u32> {
        self.check_known(f.stream)?;
        let mut block = f.unpadded()?;
        if f.flags & flag::PRIORITY != 0 {
            block = block.get(5..).ok_or(code::FRAME_SIZE_ERROR)?;
        }
        let end = f.flags & flag::END_STREAM != 0;
        if f.flags & flag::END_HEADERS != 0 {
            return self.on_block(f.stream, end, block, events);
        }
        self.continuing =
            Some(Unfinished { stream: f.stream, end, block: block.to_vec(), frames: 1 });
        Ok(())
    }

    fn on_continuation(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), u32> {
        let mut unfinished = self.continuing.take().ok_or(code::PROTOCOL_ERROR)?;
        unfinished.block.extend_from_slice(f.payload);
        unfinished.frames += 1;
        let cost = unfinished.block.len() + unfinished.frames * FRAME_HEADER;
        if cost > self.settings.max_header_list * 2 {
            return Err(code::ENHANCE_YOUR_CALM);
        }
        if f.flags & flag::END_HEADERS != 0 {
            return self.on_block(unfinished.stream, unfinished.end, &unfinished.block, events);
        }
        self.continuing = Some(unfinished);
        Ok(())
    }

    fn on_block(
        &mut self,
        stream: u32,
        end: bool,
        block: &[u8],
        events: &mut Vec<Event>,
    ) -> Result<(), u32> {
        // The table has to follow every block, also that of a request that nobody waits for.
        let fields = match self.decoder.decode(block) {
            Ok(fields) => Ok(fields),
            Err(HpackError::ListTooLarge) => Err(code::ENHANCE_YOUR_CALM),
            Err(HpackError::Expansion) => return Err(code::ENHANCE_YOUR_CALM),
            Err(_) => return Err(code::COMPRESSION_ERROR),
        };
        let Some(s) = self.streams.get(&stream) else { return Ok(()) };
        let (has_answer, is_done) = (s.has_answer, s.remote_done);
        let read = match fields {
            _ if is_done => Err(code::STREAM_CLOSED),
            Err(code) => Err(code),
            Ok(fields) if has_answer => {
                // Trailers, which end the answer and nobody reads.
                let is_right = end && check_trailers(&fields).is_ok();
                if is_right { Ok(None) } else { Err(code::PROTOCOL_ERROR) }
            }
            Ok(fields) if fields.len() > self.settings.max_fields => Err(code::ENHANCE_YOUR_CALM),
            Ok(fields) => response_of(&fields).map(Some).map_err(|()| code::PROTOCOL_ERROR),
        };
        match read {
            Err(code) => self.refuse(stream, code, events),
            // An interim answer, before the one that counts (section 8.1).
            Ok(Some(head)) if head.status < 200 && !end => {}
            Ok(Some(head)) if head.status < 200 => {
                self.refuse(stream, code::PROTOCOL_ERROR, events);
            }
            Ok(Some(head)) => self.on_answer(stream, head, end, events),
            Ok(None) => self.end(stream, events),
        }
        Ok(())
    }

    fn on_answer(&mut self, stream: u32, head: Head, end: bool, events: &mut Vec<Event>) {
        let Some(s) = self.streams.get_mut(&stream) else { return };
        s.has_answer = true;
        // Without a body, the length is that of the one that a `GET` would have (RFC 9110, section 8.6).
        let has_length = !s.is_head && head.status != 304;
        s.length = head.length.filter(|_| has_length);
        events.push(Event::Head { stream, status: head.status, headers: head.headers });
        if end {
            self.end(stream, events);
        }
    }

    fn on_reset(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), u32> {
        self.check_known(f.stream)?;
        if f.payload.len() != 4 {
            return Err(code::FRAME_SIZE_ERROR);
        }
        // After the whole answer, the server only says that it needs no more of the request (section 8.1).
        if self.streams.remove(&f.stream).is_some_and(|s| !s.remote_done) {
            events.push(Event::Reset { stream: f.stream, code: u32_at(f.payload) });
        }
        Ok(())
    }

    fn on_settings(&mut self, f: &Frame<'_>) -> Result<(), u32> {
        if f.stream != 0 {
            return Err(code::PROTOCOL_ERROR);
        }
        let is_answer = f.flags & flag::ACK != 0;
        if !f.payload.len().is_multiple_of(6) || (is_answer && !f.payload.is_empty()) {
            return Err(code::FRAME_SIZE_ERROR);
        }
        if is_answer {
            return Ok(());
        }
        self.got_settings = true;
        for item in f.payload.chunks(6) {
            self.on_setting(u16::from_be_bytes([item[0], item[1]]), u32_at(&item[2..]))?;
        }
        frame(&mut self.out, kind::SETTINGS, flag::ACK, 0, &[]);
        self.flush();
        Ok(())
    }

    fn on_setting(&mut self, id: u16, value: u32) -> Result<(), u32> {
        match id {
            setting::HEADER_TABLE_SIZE => {
                self.encoder.set_max_table_size(usize::try_from(value).unwrap_or(usize::MAX));
            }
            // A server never lets the client push (section 6.5.2).
            setting::ENABLE_PUSH if value != 0 => return Err(code::PROTOCOL_ERROR),
            setting::MAX_CONCURRENT_STREAMS => self.peer_streams = value,
            setting::INITIAL_WINDOW_SIZE => {
                let delta = i64::from(value) - i64::from(self.peer_window);
                self.peer_window = value;
                let mut windows = self.streams.values_mut().map(|s| {
                    s.send_window += delta;
                    s.send_window
                });
                if i64::from(value) > MAX_WINDOW || windows.any(|window| window > MAX_WINDOW) {
                    return Err(code::FLOW_CONTROL_ERROR);
                }
            }
            setting::MAX_FRAME_SIZE => {
                if !(DEFAULT_FRAME_SIZE..=LARGEST_FRAME_SIZE).contains(&value) {
                    return Err(code::PROTOCOL_ERROR);
                }
                self.peer_frame_size = value as usize;
            }
            _ => {}
        }
        Ok(())
    }

    fn on_ping(&mut self, f: &Frame<'_>) -> Result<(), u32> {
        if f.stream != 0 {
            return Err(code::PROTOCOL_ERROR);
        }
        if f.payload.len() != 8 {
            return Err(code::FRAME_SIZE_ERROR);
        }
        if f.flags & flag::ACK == 0 {
            frame(&mut self.out, kind::PING, flag::ACK, 0, f.payload);
        }
        Ok(())
    }

    fn on_go_away(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), u32> {
        if f.stream != 0 {
            return Err(code::PROTOCOL_ERROR);
        }
        if f.payload.len() < 8 {
            return Err(code::FRAME_SIZE_ERROR);
        }
        let last = u32_at(f.payload) & LAST_STREAM;
        self.is_away = true;
        events.push(Event::GoAway { code: u32_at(&f.payload[4..]) });
        // The server did nothing with the ones after `last` (section 6.8).
        for stream in self.streams.split_off(&(last + 1)).into_keys() {
            events.push(Event::Reset { stream, code: code::REFUSED_STREAM });
        }
        Ok(())
    }

    fn on_window_update(&mut self, f: &Frame<'_>, events: &mut Vec<Event>) -> Result<(), u32> {
        if f.payload.len() != 4 {
            return Err(code::FRAME_SIZE_ERROR);
        }
        let more = i64::from(u32_at(f.payload) & LAST_STREAM);
        if f.stream == 0 {
            self.send_window += more;
            if more == 0 {
                return Err(code::PROTOCOL_ERROR);
            }
            if self.send_window > MAX_WINDOW {
                return Err(code::FLOW_CONTROL_ERROR);
            }
        } else {
            self.check_known(f.stream)?;
            if let Some(s) = self.streams.get_mut(&f.stream) {
                s.send_window += more;
                let is_large = s.send_window > MAX_WINDOW;
                if more == 0 || is_large {
                    let code =
                        if is_large { code::FLOW_CONTROL_ERROR } else { code::PROTOCOL_ERROR };
                    self.refuse(f.stream, code, events);
                    return Ok(());
                }
            }
        }
        self.flush();
        Ok(())
    }

    /// Writes what the windows allow, a frame of each request in turn.
    fn flush(&mut self) {
        let mut turns: VecDeque<u32> = self.streams.keys().copied().collect();
        while let Some(id) = turns.pop_front() {
            if self.send_frame(id) {
                turns.push_back(id);
            }
        }
    }

    /// Writes one frame of the body of `id`; whether more of it may go.
    fn send_frame(&mut self, id: u32) -> bool {
        let Some(s) = self.streams.get_mut(&id).filter(|s| !s.local_done) else { return false };
        let window = usize::try_from(s.send_window.min(self.send_window)).unwrap_or(0);
        let size = s.pending.len().min(window).min(self.peer_frame_size);
        let is_last = size == s.pending.len() && s.end_after;
        if size == 0 && !is_last {
            return false;
        }
        let data: Vec<u8> = s.pending.drain(..size).collect();
        // At most a frame, of less than 2^24 bytes.
        let sent = i64::try_from(size).unwrap_or(i64::MAX);
        s.send_window -= sent;
        self.send_window -= sent;
        s.local_done = is_last;
        let is_over = is_last && s.remote_done;
        frame(&mut self.out, kind::DATA, if is_last { flag::END_STREAM } else { 0 }, id, &data);
        if is_over {
            self.streams.remove(&id);
        }
        !is_last
    }
}

#[cfg(test)]
#[path = "http2_client_tests.rs"]
mod tests;
