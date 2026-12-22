//! Readers of the call frame information of 64-bit little-endian programs: [`EhFrame`] for `.eh_frame` and
//! [`EhFrameHdr`] for `.eh_frame_hdr`.

use std::{error, fmt, result};

use crate::constants::DwEhPe;

mod cfi;
pub use cfi::*;

mod pointer;
pub use pointer::*;

mod reader;
use reader::Reader;

/// An error that occurred when parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Hit the end of input before it was expected.
    UnexpectedEof,
    /// Found an unsigned LEB128 value that does not fit in 64 bits.
    BadUnsignedLeb128,
    /// Found a signed LEB128 value that does not fit in 64 bits.
    BadSignedLeb128,
    /// Found an unknown reserved length value.
    UnknownReservedLength(u32),
    /// Found a version of a structure that is not known.
    UnknownVersion(u8),
    /// The CIE has an augmentation string that is not known.
    UnknownAugmentation,
    /// Found an unknown pointer encoding.
    UnknownPointerEncoding(DwEhPe),
    /// The pointer encoding is valid and has no support here.
    UnsupportedPointerEncoding(DwEhPe),
    /// Did not find an entry at the given offset.
    NoEntryAtGivenOffset(usize),
    /// Expected to find a CIE ID, but found something else.
    NotCieId(usize),
    /// The CIE pointer of an FDE is before the start of the section.
    OffsetOutOfBounds(usize),
    /// The base address that a relative pointer needs is not known.
    UndefinedBase(DwEhPe),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid call frame information: {self:?}")
    }
}

impl error::Error for Error {}

/// The result of a parse.
pub type Result<T> = result::Result<T, Error>;
