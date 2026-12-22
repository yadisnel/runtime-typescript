//! The error of a text that is not in its format.

use std::fmt;

/// The format of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// RFC 4648, sections 4 and 5.
    Base64,
    /// RFC 4648, section 6, or the alphabet of Crockford.
    Base32,
    /// RFC 4648, section 8.
    Hex,
}

/// A text that is not in its format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed {
    /// The format that was asked for.
    pub format: Format,
    /// The place in bytes of the character that does not belong, or the length of a text that ends too early.
    pub at: usize,
}

impl Malformed {
    /// The stable code of the error in the program.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self.format {
            Format::Base64 => "ERR_BASE64",
            Format::Base32 => "ERR_BASE32",
            Format::Hex => "ERR_HEX",
        }
    }
}

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.format {
            Format::Base64 => "base64",
            Format::Base32 => "base32",
            Format::Hex => "hexadecimal",
        };
        write!(f, "invalid {name} at position {}", self.at)
    }
}

impl std::error::Error for Malformed {}
