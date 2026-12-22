//! The messages that a consumer asks for.

use rt_json_core::Object;

use crate::jetstream::json;
use crate::proto::Message;

const HEARTBEAT: u16 = 100;
const NO_MESSAGES: u16 = 404;
const TIMED_OUT: u16 = 408;
const CONFLICT: u16 = 409;
/// The texts of a conflict after which another request can go on.
const PASSING: [&str; 5] =
    ["batch completed", "exceeded maxwaiting", "leadership change", "message size exceeds maxbytes", "server shutdown"];

/// A request for messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// The most messages.
    pub batch: u64,
    /// How long it waits for them, in nanoseconds.
    pub expires: u64,
    /// How often the server says that it is there, in nanoseconds, when it does.
    pub heartbeat: Option<u64>,
}

impl Request {
    /// The content of the request.
    #[must_use]
    pub fn payload(self) -> String {
        let mut content = Object::new();
        content.insert("batch", self.batch);
        content.insert("expires", self.expires);
        if let Some(heartbeat) = self.heartbeat {
            content.insert("idle_heartbeat", heartbeat);
        }
        json(content)
    }
}

/// What a message is for whoever asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// A message of the stream.
    Message,
    /// The server says that it is there.
    Heartbeat,
    /// The request ended.
    End,
    /// The consumer is of no use, with the reason.
    Failed(String),
}

/// The messages of one consumer that are on their way.
#[derive(Clone, Copy, Debug)]
pub struct Pull {
    batch: u64,
    missing: u64,
}

impl Pull {
    /// The state after a request for `batch` messages.
    #[must_use]
    pub fn new(batch: u64) -> Self {
        Self { batch, missing: batch }
    }

    /// Reads a message that came. [`Taken::End`] comes with the last request that the server ends, and a fetch ends too
    /// when [`Pull::missing`] is 0.
    pub fn take(&mut self, message: &Message) -> Taken {
        let Some((code, text)) = &message.status else {
            self.missing = self.missing.saturating_sub(1);
            return Taken::Message;
        };
        let is_passing = PASSING.iter().any(|passing| text.to_ascii_lowercase().starts_with(passing));
        match *code {
            HEARTBEAT => Taken::Heartbeat,
            NO_MESSAGES | TIMED_OUT => self.end(message),
            CONFLICT if is_passing => self.end(message),
            _ => Taken::Failed(format!("{code} {text}")),
        }
    }

    /// Takes off the messages that a request leaves. One that does not say how many leaves all.
    fn end(&mut self, message: &Message) -> Taken {
        let left = message.header("Nats-Pending-Messages").and_then(|left| left.parse().ok());
        self.missing = self.missing.saturating_sub(left.unwrap_or(self.missing));
        Taken::End
    }

    /// How many messages are on their way.
    #[must_use]
    pub fn missing(&self) -> u64 {
        self.missing
    }

    /// How many messages to ask for, so an endless consumer has them before it needs them: when half of a batch is
    /// missing or less, those that complete it.
    pub fn refill(&mut self) -> Option<u64> {
        if self.missing > self.batch / 2 {
            return None;
        }
        let more = self.batch - self.missing;
        self.missing = self.batch;
        Some(more)
    }

    /// Notes that the requests are lost, when the connection is or when the heartbeats stop.
    pub fn reset(&mut self) {
        self.missing = 0;
    }
}
