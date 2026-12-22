//! Why a name has no answer.

use std::fmt;

/// Why a name has no answer. Each one is a `NetError`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The name is not there, has no records of the type, or cannot be a name.
    NotFound(String),
    /// Every server failed or did not answer in time.
    NoServer(String),
}

impl Error {
    /// The stable code of the error in the program.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound(_) => "ERR_DNS_NOTFOUND",
            Error::NoServer(_) => "ERR_DNS_NO_SERVER",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound(name) => write!(f, "{name} has no records of this type in the DNS"),
            Error::NoServer(name) => write!(f, "no DNS server answered for {name}"),
        }
    }
}

impl std::error::Error for Error {}
