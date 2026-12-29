//! What a domain name does with each code point: the mapping of UTS #46, and the properties that the rules of RFC 5892
//! and RFC 5893 ask for.

use crate::idna_tables::{MAPPED, RECORDS, RECORDS_OF_BLOCKS, RECORDS_OF_INDEX};
use crate::properties::place;

/// The status, whether it is a mark and the joining type of a code point, packed; its bidirectional class; and where its
/// mapping starts and how long it is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Record(pub u8, pub u8, pub u16, pub u8);

/// What UTS #46 does with a code point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// No domain has it.
    Disallowed,
    /// It stays as it is.
    Valid,
    /// These take its place.
    Mapped(&'static [u32]),
    /// It is left out.
    Ignored,
}

/// The classes of the bidirectional algorithm that a rule of RFC 5893 names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bidi {
    /// `L`.
    Left,
    /// `R`.
    Right,
    /// `AL`.
    ArabicLetter,
    /// `EN`.
    EuropeanNumber,
    /// `ES`, `CS`, `ET`, `ON` and `BN`: a label of either direction has them.
    Neutral,
    /// `AN`.
    ArabicNumber,
    /// `NSM`.
    Mark,
    /// Any other.
    Other,
}

/// `Joining_Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joining {
    /// `U`.
    None,
    /// `C`.
    Causing,
    /// `D`.
    Dual,
    /// `L`.
    Left,
    /// `R`.
    Right,
    /// `T`.
    Transparent,
}

fn record(cp: u32) -> Record {
    RECORDS[usize::from(RECORDS_OF_BLOCKS[place(&RECORDS_OF_INDEX, cp)])]
}

/// What UTS #46 does with `cp` when its processing is not the transitional one.
#[must_use]
pub fn status(cp: u32) -> Status {
    let Record(packed, _, at, len) = record(cp);
    match packed & 3 {
        0 => Status::Disallowed,
        1 => Status::Valid,
        2 => Status::Mapped(&MAPPED[usize::from(at)..usize::from(at) + usize::from(len)]),
        _ => Status::Ignored,
    }
}

/// Whether the general category of `cp` is one of the marks.
#[must_use]
pub fn is_mark(cp: u32) -> bool {
    record(cp).0 >> 2 & 1 == 1
}

/// The joining type of `cp`.
#[must_use]
pub fn joining(cp: u32) -> Joining {
    match record(cp).0 >> 3 {
        0 => Joining::None,
        1 => Joining::Causing,
        2 => Joining::Dual,
        3 => Joining::Left,
        4 => Joining::Right,
        _ => Joining::Transparent,
    }
}

/// The bidirectional class of `cp`.
#[must_use]
pub fn bidi(cp: u32) -> Bidi {
    match record(cp).1 {
        0 => Bidi::Left,
        1 => Bidi::Right,
        2 => Bidi::ArabicLetter,
        3 => Bidi::EuropeanNumber,
        4 | 5 | 7 | 9 | 13 => Bidi::Neutral,
        6 => Bidi::ArabicNumber,
        8 => Bidi::Mark,
        _ => Bidi::Other,
    }
}
