//! WebSocket (RFC 6455) without I/O, of a server and of a client, with `permessage-deflate` (RFC 7692). [`handshake`] has
//! the fields of the request that starts it. After it, the bytes of the other side go in with [`Conn::feed`], which gives
//! the messages whole, and what there is to write comes out of [`Conn::take_output`].

mod deflate;
pub mod handshake;

use std::fmt;

/// The most bytes of a message, by default.
pub const MAX_MESSAGE: usize = 16 << 20;
/// The most bytes of a control frame (RFC 6455, section 5.5).
const MAX_CONTROL: usize = 125;
/// The bytes of a mask.
const MASK: usize = 4;

const FIN: u8 = 0x80;
/// The bit of a message with `permessage-deflate`.
const RSV1: u8 = 0x40;
const RSV2_AND_3: u8 = 0x30;
const MASKED: u8 = 0x80;
/// The lengths that say that the length comes in the next 2 or 8 bytes.
const LENGTH_16: u8 = 126;
const LENGTH_64: u8 = 127;

/// The kinds of frames (RFC 6455, section 5.2).
mod opcode {
    pub(super) const CONTINUATION: u8 = 0;
    pub(super) const TEXT: u8 = 1;
    pub(super) const BINARY: u8 = 2;
    pub(super) const CLOSE: u8 = 8;
    pub(super) const PING: u8 = 9;
    pub(super) const PONG: u8 = 10;
}

/// The codes of an end (RFC 6455, section 7.4.1).
pub mod close {
    /// The purpose of the connection is fulfilled.
    pub const NORMAL: u16 = 1000;
    /// The server ends, or the page that had the connection is no longer there.
    pub const GOING_AWAY: u16 = 1001;
    /// The other side gave no code. No frame carries it.
    pub const NONE: u16 = 1005;
    /// The connection ended without a close frame. No frame carries it.
    pub const ABNORMAL: u16 = 1006;
    /// A frame that breaks the protocol.
    pub const PROTOCOL_ERROR: u16 = 1002;
    /// Data that is not what its message says, such as a text outside UTF-8.
    pub const INVALID_DATA: u16 = 1007;
    /// A message over the limit.
    pub const TOO_BIG: u16 = 1009;
    /// The program failed.
    pub const INTERNAL_ERROR: u16 = 1011;
}

/// The side of a connection.
#[derive(Clone, Copy, Debug)]
pub enum Side {
    /// The side that accepted it.
    Server,
    /// The side that started it, with what gives the mask of each frame: random bytes that nobody can guess
    /// (RFC 6455, section 5.3).
    Client(fn() -> [u8; MASK]),
}

/// How a connection works.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// The side.
    pub side: Side,
    /// When the two sides agreed on `permessage-deflate`, the window of what this one sends: the power of two of its bytes.
    pub compress: Option<u8>,
    /// The most bytes of a message, decompressed.
    pub max_message: usize,
}

/// What a connection gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A message of text.
    Text(String),
    /// A message of bytes.
    Binary(Vec<u8>),
    /// A ping, whose answer is in the output.
    Ping(Vec<u8>),
    /// The answer to a ping, or one that nobody asked for.
    Pong(Vec<u8>),
    /// The other side ends the connection, or this one does because the other broke the protocol. Nothing comes after it.
    Close {
        /// The code of the end.
        code: u16,
        /// Why, in the words of whoever ends it.
        reason: String,
    },
}

/// Why something is not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// This side ended the connection.
    Closed,
    /// A ping, a pong or a reason of more than 125 bytes with its code.
    TooLong,
    /// A code that an end cannot give, or a reason without a code.
    Code,
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Closed => "the WebSocket is closed",
            Self::TooLong => "a control frame of a WebSocket has 125 bytes at most",
            Self::Code => "a WebSocket does not end with that code, nor with a reason alone",
        })
    }
}

impl std::error::Error for SendError {}

/// A message that has not come whole.
#[derive(Debug)]
struct Partial {
    is_text: bool,
    is_compressed: bool,
    data: Vec<u8>,
}

/// A WebSocket after its handshake.
#[derive(Debug)]
pub struct Conn {
    settings: Settings,
    buf: Vec<u8>,
    partial: Option<Partial>,
    out: Vec<u8>,
    has_sent_close: bool,
    /// Nothing more is read: the other side ended, or broke the protocol.
    is_done: bool,
}

/// Why this side ends a connection.
type Broken = (u16, &'static str);

/// The first bytes of a frame.
struct Header {
    first: u8,
    length: usize,
    mask: Option<[u8; MASK]>,
    /// Its own bytes.
    size: usize,
}

impl Header {
    fn opcode(&self) -> u8 {
        self.first & 0x0f
    }

    fn is_control(&self) -> bool {
        self.first & 0x08 != 0
    }

    fn is_final(&self) -> bool {
        self.first & FIN != 0
    }

    /// The header at the start of `buf`, when it is whole.
    fn read(buf: &[u8]) -> Result<Option<Self>, Broken> {
        let &[first, second, ref rest @ ..] = buf else { return Ok(None) };
        let (length, taken) = match second & !MASKED {
            LENGTH_16 => match rest.first_chunk() {
                Some(bytes) => (u64::from(u16::from_be_bytes(*bytes)), 2),
                None => return Ok(None),
            },
            LENGTH_64 => match rest.first_chunk() {
                Some(bytes) => (u64::from_be_bytes(*bytes), 8),
                None => return Ok(None),
            },
            length => (u64::from(length), 0),
        };
        // Each length has one form, the shortest (section 5.2).
        let least = [(2, u64::from(LENGTH_16)), (8, 1 << 16)].into_iter().find(|(size, _)| *size == taken);
        if least.is_some_and(|(_, least)| length < least) || length > u64::MAX >> 1 {
            return Err((close::PROTOCOL_ERROR, "a length in the wrong form"));
        }
        let mask = match (second & MASKED != 0, rest.get(taken..).and_then(<[u8]>::first_chunk)) {
            (false, _) => None,
            (true, Some(mask)) => Some(*mask),
            (true, None) => return Ok(None),
        };
        let size = 2 + taken + if mask.is_some() { MASK } else { 0 };
        Ok(Some(Self { first, length: usize::try_from(length).unwrap_or(usize::MAX), mask, size }))
    }
}

fn apply_mask(data: &mut [u8], mask: [u8; MASK]) {
    data.iter_mut().zip(mask.iter().cycle()).for_each(|(byte, mask)| *byte ^= mask);
}

/// Whether the frame of an end may carry `code` (RFC 6455, section 7.4, and the registry of IANA).
fn is_known(code: u16) -> bool {
    matches!(code, 1000..=1003 | 1007..=1014 | 3000..=4999)
}

impl Conn {
    /// A connection whose handshake has ended.
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        Self { settings, buf: Vec::new(), partial: None, out: Vec::new(), has_sent_close: false, is_done: false }
    }

    /// The bytes to write.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// The bytes that wait to be written.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.out.len()
    }

    /// Whether both sides have ended: the socket may close once the output is written.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.is_done && self.has_sent_close
    }

    /// Sends a message of text.
    ///
    /// # Errors
    ///
    /// [`SendError::Closed`].
    pub fn send_text(&mut self, text: &str) -> Result<(), SendError> {
        self.send(opcode::TEXT, text.as_bytes())
    }

    /// Sends a message of bytes.
    ///
    /// # Errors
    ///
    /// [`SendError::Closed`].
    pub fn send_binary(&mut self, data: &[u8]) -> Result<(), SendError> {
        self.send(opcode::BINARY, data)
    }

    fn send(&mut self, opcode: u8, data: &[u8]) -> Result<(), SendError> {
        if self.has_sent_close || self.is_done {
            return Err(SendError::Closed);
        }
        let shorter = self.settings.compress.map(|bits| deflate::compress(data, bits));
        match shorter.filter(|shorter| shorter.len() < data.len()) {
            Some(shorter) => self.write_frame(RSV1 | opcode, &shorter),
            None => self.write_frame(opcode, data),
        }
        Ok(())
    }

    /// Sends a ping, which the other side answers with a pong of the same bytes.
    ///
    /// # Errors
    ///
    /// [`SendError::Closed`] and [`SendError::TooLong`].
    pub fn ping(&mut self, data: &[u8]) -> Result<(), SendError> {
        if self.has_sent_close || self.is_done {
            return Err(SendError::Closed);
        }
        if data.len() > MAX_CONTROL {
            return Err(SendError::TooLong);
        }
        self.write_frame(opcode::PING, data);
        Ok(())
    }

    /// Ends the connection with a code, or without one. The other side answers, and its messages on the way still come.
    /// Ending twice does nothing.
    ///
    /// # Errors
    ///
    /// [`SendError::Code`] and [`SendError::TooLong`].
    pub fn close(&mut self, code: Option<u16>, reason: &str) -> Result<(), SendError> {
        if code.is_some_and(|code| !is_known(code)) || (code.is_none() && !reason.is_empty()) {
            return Err(SendError::Code);
        }
        if reason.len() > MAX_CONTROL - 2 {
            return Err(SendError::TooLong);
        }
        self.write_close(code, reason);
        Ok(())
    }

    fn write_close(&mut self, code: Option<u16>, reason: &str) {
        if !std::mem::replace(&mut self.has_sent_close, true) {
            let code = code.map(u16::to_be_bytes);
            let payload = [code.as_ref().map_or(&[][..], |code| &code[..]), reason.as_bytes()].concat();
            self.write_frame(opcode::CLOSE, &payload);
        }
    }

    /// Writes a whole frame, whose first bits and opcode are `first`.
    fn write_frame(&mut self, first: u8, data: &[u8]) {
        let mask = match self.settings.side {
            Side::Server => None,
            Side::Client(mask) => Some(mask()),
        };
        let masked = if mask.is_some() { MASKED } else { 0 };
        self.out.push(FIN | first);
        match (u8::try_from(data.len()), u16::try_from(data.len())) {
            (Ok(length), _) if length < LENGTH_16 => self.out.push(masked | length),
            (_, Ok(length)) => {
                self.out.push(masked | LENGTH_16);
                self.out.extend_from_slice(&length.to_be_bytes());
            }
            _ => {
                self.out.push(masked | LENGTH_64);
                self.out.extend_from_slice(&u64::try_from(data.len()).unwrap_or(u64::MAX).to_be_bytes());
            }
        }
        self.out.extend(mask.iter().flatten());
        let start = self.out.len();
        self.out.extend_from_slice(data);
        if let Some(mask) = mask {
            apply_mask(&mut self.out[start..], mask);
        }
    }

    /// Takes the bytes of the other side, and gives what they complete.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        if self.is_done {
            return events;
        }
        self.buf.extend_from_slice(bytes);
        if let Err((code, reason)) = self.read_frames(&mut events) {
            self.write_close(Some(code), reason);
            events.push(self.end(code, reason.to_owned()));
        }
        events
    }

    /// The socket ended: the end of a connection that did not say so, if it had not ended before.
    pub fn finish(&mut self) -> Option<Event> {
        self.has_sent_close = true;
        (!self.is_done).then(|| self.end(close::ABNORMAL, String::new()))
    }

    fn end(&mut self, code: u16, reason: String) -> Event {
        self.is_done = true;
        self.buf = Vec::new();
        self.partial = None;
        Event::Close { code, reason }
    }

    fn read_frames(&mut self, events: &mut Vec<Event>) -> Result<(), Broken> {
        let mut buf = std::mem::take(&mut self.buf);
        let mut at = 0;
        while !self.is_done {
            let Some(header) = Header::read(&buf[at..])? else { break };
            self.check(&header)?;
            let Some(data) = buf.get_mut(at + header.size..).and_then(|rest| rest.get_mut(..header.length)) else {
                break;
            };
            if let Some(mask) = header.mask {
                apply_mask(data, mask);
            }
            at += header.size + header.length;
            events.extend(self.on_frame(&header, data)?);
        }
        if !self.is_done {
            buf.drain(..at);
            self.buf = buf;
        }
        Ok(())
    }

    /// Checks what a header says before its data comes.
    fn check(&self, header: &Header) -> Result<(), Broken> {
        let wrong = |what| Err((close::PROTOCOL_ERROR, what));
        if header.mask.is_some() != matches!(self.settings.side, Side::Server) {
            return wrong("only a client masks its frames");
        }
        // The first frame of a message says whether it is compressed (RFC 7692, section 6).
        let starts = matches!(header.opcode(), opcode::TEXT | opcode::BINARY);
        let is_compressed = header.first & RSV1 != 0;
        if header.first & RSV2_AND_3 != 0 || (is_compressed && !(starts && self.settings.compress.is_some())) {
            return wrong("a reserved bit");
        }
        if header.is_control() {
            let is_right = header.opcode() <= opcode::PONG && header.is_final() && header.length <= MAX_CONTROL;
            return if is_right { Ok(()) } else { wrong("a wrong control frame") };
        }
        if !starts && header.opcode() != opcode::CONTINUATION {
            return wrong("an unknown kind of frame");
        }
        if starts == self.partial.is_some() {
            return wrong("a message inside another or a part of none");
        }
        let before = self.partial.as_ref().map_or(0, |partial| partial.data.len());
        if header.length > self.settings.max_message.saturating_sub(before) {
            return Err((close::TOO_BIG, "a message over the limit"));
        }
        Ok(())
    }

    fn on_frame(&mut self, header: &Header, data: &[u8]) -> Result<Option<Event>, Broken> {
        match header.opcode() {
            opcode::CLOSE => return self.on_close(data).map(Some),
            opcode::PING => {
                // Nothing goes after the end of this side.
                if !self.has_sent_close {
                    self.write_frame(opcode::PONG, data);
                }
                return Ok(Some(Event::Ping(data.to_vec())));
            }
            opcode::PONG => return Ok(Some(Event::Pong(data.to_vec()))),
            _ => {}
        }
        let is_text = header.opcode() == opcode::TEXT;
        let new = || Partial { is_text, is_compressed: header.first & RSV1 != 0, data: Vec::new() };
        let mut partial = self.partial.take().unwrap_or_else(new);
        partial.data.extend_from_slice(data);
        if !header.is_final() {
            self.partial = Some(partial);
            return Ok(None);
        }
        let data = if partial.is_compressed {
            deflate::decompress(&partial.data, self.settings.max_message)?
        } else {
            partial.data
        };
        if !partial.is_text {
            return Ok(Some(Event::Binary(data)));
        }
        let text = String::from_utf8(data).map_err(|_| (close::INVALID_DATA, "a text outside UTF-8"))?;
        Ok(Some(Event::Text(text)))
    }

    fn on_close(&mut self, data: &[u8]) -> Result<Event, Broken> {
        let (code, reason) = match data {
            [] => (None, ""),
            [high, low, reason @ ..] => {
                let code = u16::from_be_bytes([*high, *low]);
                if !is_known(code) {
                    return Err((close::PROTOCOL_ERROR, "a wrong code of the end"));
                }
                let reason = std::str::from_utf8(reason);
                (Some(code), reason.map_err(|_| (close::INVALID_DATA, "a reason outside UTF-8"))?)
            }
            [_] => return Err((close::PROTOCOL_ERROR, "half a code of the end")),
        };
        self.write_close(code, "");
        Ok(self.end(code.unwrap_or(close::NONE), reason.to_owned()))
    }
}
