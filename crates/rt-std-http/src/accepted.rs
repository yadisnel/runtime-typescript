//! A WebSocket that the server accepted, between the program, which asks for its messages and leaves
//! others, and the connection, which reads and writes the bytes and says what time it is.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::poll_fn;
use std::task::{Context, Poll};

use rt_abi::request_entry::{begin_stream, end_stream};

use crate::client::socket::{End, Message};
use crate::waits::Waits;
use crate::ws::{Conn, Event, SendError, Settings, close};

/// The time without a word from the client after which it gets a ping, and that it has to answer it.
pub const PING_MS: u64 = 30_000;
/// How long a side that has ended waits for the end of the other one.
const LAST_WAIT_MS: u64 = 5_000;
/// The messages that wait for the program, and their bytes: with more, the connection reads no more.
const MAX_MESSAGES: usize = 64;
const MAX_BYTES: usize = 1 << 20;

/// What the program asks for.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// The bytes that may wait for the client: with more, the WebSocket ends.
    pub max_buffered: usize,
    /// How long the client may send no message, in milliseconds.
    pub idle_ms: Option<u64>,
}

/// The times of a WebSocket, in the milliseconds of the connection.
#[derive(Debug, Default)]
struct Times {
    /// The last bytes of the client.
    heard: u64,
    /// The last message of the client.
    message: u64,
    /// The ping that has no answer.
    pinged: Option<u64>,
    /// Since when the client has all that this side sends, its end too.
    ended: Option<u64>,
}

#[derive(Debug)]
struct State {
    conn: Conn,
    /// Whether this side has ended.
    is_ending: bool,
    messages: VecDeque<Message>,
    /// The bytes of the messages.
    size: usize,
    end: Option<End>,
    /// The bytes that the connection is writing.
    writing: usize,
    times: Option<Times>,
    waits: Waits,
}

/// A WebSocket that the server accepted.
#[derive(Debug)]
pub struct Accepted {
    /// The request.
    id: i64,
    options: Options,
    state: RefCell<State>,
}

impl State {
    fn buffered(&self) -> usize {
        self.conn.waiting() + self.writing
    }

    /// Whether the connection may read more messages.
    fn has_room(&self) -> bool {
        self.messages.len() < MAX_MESSAGES && self.size < MAX_BYTES
    }

    fn close(&mut self, code: Option<u16>, reason: &str) -> Result<(), SendError> {
        self.conn.close(code, reason)?;
        self.is_ending = true;
        self.waits.wake();
        Ok(())
    }

    /// Ends this side with one of the codes of the protocol, which are always right.
    fn end_with(&mut self, code: u16, reason: &str) {
        let closed = self.close(Some(code), reason);
        debug_assert!(closed.is_ok(), "a wrong end: {code} {reason}");
    }

    /// Ends this side when more than `most` bytes wait for the client.
    fn check_buffered(&mut self, most: usize) {
        if self.buffered() > most {
            self.end_with(close::TOO_BIG, "the client does not take its messages");
        }
    }

    fn push(&mut self, message: Message, now_ms: u64) {
        self.size += size_of(&message);
        self.messages.push_back(message);
        if let Some(times) = &mut self.times {
            times.message = now_ms;
        }
    }

    fn keep(&mut self, event: Event, now_ms: u64) {
        match event {
            Event::Text(text) => self.push(Message::Text(text), now_ms),
            Event::Binary(data) => self.push(Message::Binary(data), now_ms),
            Event::Close { code, reason } => {
                self.end.get_or_insert(End { code, reason });
            }
            Event::Ping(_) | Event::Pong(_) => {}
        }
    }

    /// Nobody is on the other side.
    fn lose(&mut self) {
        if let Some(event) = self.conn.finish() {
            self.keep(event, 0);
        }
        self.waits.wake();
    }
}

fn size_of(message: &Message) -> usize {
    match message {
        Message::Text(text) => text.len(),
        Message::Binary(data) => data.len(),
    }
}

impl Accepted {
    /// The WebSocket of the request `id`, whose handshake agreed on `settings`.
    #[must_use]
    pub fn new(id: i64, settings: Settings, options: Options) -> Self {
        let state = State {
            conn: Conn::new(settings),
            is_ending: false,
            messages: VecDeque::new(),
            size: 0,
            end: None,
            writing: 0,
            times: None,
            waits: Waits::default(),
        };
        Self { id, options, state: RefCell::new(state) }
    }

    /// The program begins to listen: the request goes on until [`Self::finish`], and its time does not count.
    pub fn open(&self) {
        begin_stream(self.id);
    }

    /// The program has nothing more to do with it.
    pub fn finish(&self) {
        end_stream(self.id);
    }

    /// The bytes that the client has not taken.
    #[must_use]
    pub fn buffered(&self) -> usize {
        self.state.borrow().buffered()
    }

    /// Leaves a message for the client. After the end of this side nobody gets it, as with a `WebSocket` of a browser. One
    /// that leaves more than the limit waiting ends this side with 1009.
    pub fn send(&self, message: &Message) {
        let mut state = self.state.borrow_mut();
        let sent = match message {
            Message::Text(text) => state.conn.send_text(text),
            Message::Binary(data) => state.conn.send_binary(data),
        };
        if sent.is_ok() {
            state.check_buffered(self.options.max_buffered);
        }
        state.waits.wake();
    }

    /// Sends a ping; nothing after the end of this side.
    ///
    /// # Errors
    ///
    /// [`SendError::TooLong`].
    pub fn ping(&self, data: &[u8]) -> Result<(), SendError> {
        let mut state = self.state.borrow_mut();
        let sent = state.conn.ping(data);
        state.waits.wake();
        if sent == Err(SendError::Closed) { Ok(()) } else { sent }
    }

    /// Ends this side. The messages of the client that are on their way still come. Ending twice does nothing.
    ///
    /// # Errors
    ///
    /// [`SendError::Code`] and [`SendError::TooLong`].
    pub fn close(&self, code: Option<u16>, reason: &str) -> Result<(), SendError> {
        self.state.borrow_mut().close(code, reason)
    }

    /// The next message, or the end after all of them.
    ///
    /// # Errors
    ///
    /// The [`End`].
    pub async fn next(&self) -> Result<Message, End> {
        poll_fn(|context| {
            let mut state = self.state.borrow_mut();
            if let Some(message) = state.messages.pop_front() {
                state.size -= size_of(&message);
                // The connection may read again.
                state.waits.wake();
                return Poll::Ready(Ok(message));
            }
            if let Some(end) = &state.end {
                return Poll::Ready(Err(end.clone()));
            }
            state.waits.wait(context);
            Poll::Pending
        })
        .await
    }

    /// Wakes the task of `context`, that of the connection, at the next change.
    pub fn watch(&self, context: &Context<'_>) {
        self.state.borrow_mut().waits.wait(context);
    }

    /// Whether the connection may read more.
    #[must_use]
    pub fn has_room(&self) -> bool {
        self.state.borrow().has_room()
    }

    /// Takes the bytes of the client.
    pub fn receive(&self, bytes: &[u8], now_ms: u64) {
        let mut state = self.state.borrow_mut();
        let events = state.conn.feed(bytes);
        if let Some(times) = &mut state.times {
            (times.heard, times.pinged) = (now_ms, None);
        }
        for event in events {
            state.keep(event, now_ms);
        }
        // The answers to its pings wait too.
        if !state.is_ending {
            state.check_buffered(self.options.max_buffered);
        }
        state.waits.wake();
    }

    /// The client has taken what [`Self::take_output`] gave last.
    pub fn written(&self) {
        self.state.borrow_mut().writing = 0;
    }

    /// What goes to the client, once it has taken all that went before.
    pub fn take_output(&self) -> Vec<u8> {
        let mut state = self.state.borrow_mut();
        let output = state.conn.take_output();
        state.writing = output.len();
        output
    }

    /// The server ends: so does the WebSocket, with 1001.
    pub fn go_away(&self) {
        let mut state = self.state.borrow_mut();
        if !state.is_ending {
            state.end_with(close::GOING_AWAY, "the server is ending");
        }
    }

    /// The connection has ended.
    pub fn lose(&self) {
        self.state.borrow_mut().lose();
    }

    /// Whether the connection may end once the output is written.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.state.borrow().conn.is_closed()
    }

    /// Does what the time asks for: a ping, the end of a client that does not answer, or that of one that is idle. Gives when
    /// there is something to do again.
    pub fn tick(&self, now_ms: u64) -> u64 {
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        let times = state.times.get_or_insert_with(|| Times { heard: now_ms, message: now_ms, ..Times::default() });
        if state.is_ending {
            if state.conn.waiting() + state.writing > 0 {
                // A client that does not read has the time that the connection gives to a write.
                return u64::MAX;
            }
            let late = times.ended.get_or_insert(now_ms).saturating_add(LAST_WAIT_MS);
            if late > now_ms {
                return late;
            }
            state.lose();
            return u64::MAX;
        }
        if state.messages.len() >= MAX_MESSAGES || state.size >= MAX_BYTES {
            // Nobody reads what the client says.
            (times.heard, times.message, times.pinged) = (now_ms, now_ms, None);
        }
        if times.pinged.is_some_and(|pinged| pinged.saturating_add(PING_MS) <= now_ms) {
            state.lose();
            return u64::MAX;
        }
        let idle = self.options.idle_ms.map_or(u64::MAX, |idle| times.message.saturating_add(idle));
        if idle <= now_ms {
            state.end_with(close::NORMAL, "no message has come for long");
            return now_ms;
        }
        if times.pinged.is_none() && times.heard.saturating_add(PING_MS) <= now_ms {
            times.pinged = Some(now_ms);
            // This side is open, and an empty ping is not too long.
            let _ = state.conn.ping(&[]);
        }
        times.pinged.unwrap_or(times.heard).saturating_add(PING_MS).min(idle)
    }
}
