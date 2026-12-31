//! Why something of `rt:nats` failed.

use std::fmt;

use rt_std_net::NetError;

use crate::{jetstream, proto};

/// Why an operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The connection failed, or an answer did not come in time.
    Net(NetError),
    /// The server, a message or a subject is of no use.
    Protocol(proto::Error),
    /// The server refused a message or a subscription, with its reason, and the connection goes on.
    Refused(String),
    /// `JetStream` refused the request.
    JetStream(jetstream::Error),
    /// A consumer is of no use, with the reason.
    Consumer(String),
    /// Nobody hears the subject of a request.
    NoResponders,
    /// An option that the client cannot use.
    Config(String),
    /// The program closed the client or drained it.
    Closed,
    /// A subscriber did not read its messages, which filled the memory that it has.
    Slow,
}

impl Error {
    /// The stable code of the error in the program.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Net(error) => error.code,
            Self::Protocol(proto::Error::Malformed | proto::Error::TooLong) => "ERR_NATS_PROTOCOL",
            Self::Protocol(proto::Error::Server(_)) | Self::Refused(_) => "ERR_NATS_SERVER",
            Self::Protocol(proto::Error::Subject) => "ERR_NATS_SUBJECT",
            Self::Protocol(proto::Error::Header) => "ERR_NATS_HEADER",
            Self::Protocol(proto::Error::Payload(_)) => "ERR_NATS_PAYLOAD",
            Self::Protocol(proto::Error::Full) => "ERR_NATS_FULL",
            Self::JetStream(_) | Self::Consumer(_) => "ERR_NATS_JETSTREAM",
            Self::NoResponders => "ERR_NATS_NO_RESPONDERS",
            Self::Config(_) => "ERR_NATS_CONFIG",
            Self::Closed => "ERR_NATS_CLOSED",
            Self::Slow => "ERR_NATS_SLOW_SUBSCRIBER",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Net(error) => error.fmt(f),
            Self::Protocol(error) => error.fmt(f),
            Self::Refused(text) => write!(f, "the server refused it: {text}"),
            Self::JetStream(error) => error.fmt(f),
            Self::Consumer(text) => write!(f, "the consumer cannot give messages: {text}"),
            Self::NoResponders => f.write_str("nobody hears the subject of the request"),
            Self::Config(text) => f.write_str(text),
            Self::Closed => f.write_str("the client is closed"),
            Self::Slow => f.write_str("the messages of a subscription were not read in time"),
        }
    }
}

impl std::error::Error for Error {}

impl From<NetError> for Error {
    fn from(error: NetError) -> Self {
        Self::Net(error)
    }
}

impl From<proto::Error> for Error {
    fn from(error: proto::Error) -> Self {
        Self::Protocol(error)
    }
}

impl From<jetstream::Error> for Error {
    fn from(error: jetstream::Error) -> Self {
        Self::JetStream(error)
    }
}
