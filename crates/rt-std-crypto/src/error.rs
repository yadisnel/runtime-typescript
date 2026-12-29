//! The errors of `rt:crypto`.

use std::fmt;

/// A `CryptoError`. No text has a part of a key or of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The data is not what the key authenticated.
    Auth,
    /// The key is malformed, or not one of the algorithm.
    Key(&'static str),
    /// Another argument is out of range.
    Input(&'static str),
    /// The system gave no random bytes.
    Random,
}

impl Error {
    /// The number of the error in `std/crypto/native.ts`, from 1: 0 is none.
    #[must_use]
    pub fn number(&self) -> u8 {
        match self {
            Error::Auth => 1,
            Error::Key(_) => 2,
            Error::Input(_) => 3,
            Error::Random => 4,
        }
    }

    /// The stable code of the error in the program.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Error::Auth => "ERR_CRYPTO_AUTH",
            Error::Key(_) => "ERR_CRYPTO_KEY",
            Error::Input(_) => "ERR_CRYPTO_INPUT",
            Error::Random => "ERR_CRYPTO_RANDOM",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Auth => "the data was changed, or it belongs to another key",
            Error::Key(text) | Error::Input(text) => text,
            Error::Random => "the system gave no random bytes",
        })
    }
}

impl std::error::Error for Error {}
