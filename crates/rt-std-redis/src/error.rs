//! Why a command failed.

use std::fmt;

use rt_std_net::NetError;

use crate::resp3::{self, ServerError};
use crate::sentinel;

/// Why a command failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The connection failed. The server may have run the command.
    Net(NetError),
    /// The server sent something that is not RESP3.
    Protocol(resp3::Error),
    /// The server refused the command or the login.
    Server(ServerError),
    /// There is no master to send the command to.
    NoMaster(sentinel::Error),
    /// The nodes do not say which one has a slot.
    NoNode(u16),
    /// The command changes the connection, which other commands share.
    Refused(String),
    /// The program closed the client.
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
            Self::Protocol(_) => "ERR_REDIS_PROTOCOL",
            Self::Server(_) => "ERR_REDIS_REPLY",
            Self::NoMaster(_) | Self::NoNode(_) => "ERR_REDIS_NO_MASTER",
            Self::Refused(_) => "ERR_REDIS_COMMAND",
            Self::Closed => "ERR_REDIS_CLOSED",
            Self::Slow => "ERR_REDIS_SLOW_SUBSCRIBER",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Net(error) => error.fmt(f),
            Self::Protocol(error) => error.fmt(f),
            Self::Server(error) => f.write_str(&error.message),
            Self::NoMaster(error) => error.fmt(f),
            Self::NoNode(slot) => write!(f, "no node has the slot {slot}"),
            Self::Refused(name) => write!(f, "{name} changes the connection, which other commands use"),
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

impl From<resp3::Error> for Error {
    fn from(error: resp3::Error) -> Self {
        Self::Protocol(error)
    }
}
