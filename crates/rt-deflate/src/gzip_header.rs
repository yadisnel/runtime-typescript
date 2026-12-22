//! The header of a gzip member (RFC 1952, 2.3), read as it arrives in constant memory: its optional fields are
//! skipped, whatever their length, and only their running CRC is kept.

use rt_hash::Crc32;

use crate::gzip::GzipError;

const FHCRC: u8 = 2;
const FEXTRA: u8 = 4;
const FNAME: u8 = 8;
const FCOMMENT: u8 = 16;
const RESERVED: u8 = 0xe0;

/// Identification bytes and the only method, DEFLATE.
const START: [u8; 3] = [0x1f, 0x8b, 8];
const FLAGS_AT: u8 = 3;
/// Bytes before the optional fields.
const FIXED_LEN: u8 = 10;

/// The part of the header the next byte belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The fixed part, with the bytes already read.
    Fixed(u8),
    /// The length of the extra field, with its low byte once read.
    ExtraLen(Option<u8>),
    /// The extra field, with the bytes left.
    Extra(u16),
    Name,
    Comment,
    /// The CRC-16 of the header, with its low byte once read.
    Checksum(Option<u8>),
    End,
}

/// Reader of one header.
#[derive(Clone, Debug)]
pub(crate) struct HeaderReader {
    part: Part,
    flags: u8,
    crc: Crc32,
}

impl HeaderReader {
    pub(crate) fn new() -> HeaderReader {
        HeaderReader { part: Part::Fixed(0), flags: 0, crc: Crc32::new() }
    }

    /// Reads what it can of `input`: the bytes taken, and whether the header ended with them.
    pub(crate) fn feed(&mut self, input: &[u8]) -> Result<(usize, bool), GzipError> {
        let mut pos = 0;
        while self.part != Part::End {
            let rest = &input[pos..];
            if rest.is_empty() {
                return Ok((pos, false));
            }
            pos += self.step(rest)?;
        }
        Ok((pos, true))
    }

    /// Reads one byte, or a run of an optional field, of a non-empty `rest`.
    fn step(&mut self, rest: &[u8]) -> Result<usize, GzipError> {
        let byte = rest[0];
        let mut taken = 1;
        let in_checksum = matches!(self.part, Part::Checksum(_));
        self.part = match self.part {
            Part::Fixed(at) => self.fixed(at, byte)?,
            Part::ExtraLen(None) => Part::ExtraLen(Some(byte)),
            Part::ExtraLen(Some(low)) => match u16::from_le_bytes([low, byte]) {
                0 => self.after(FEXTRA),
                left => Part::Extra(left),
            },
            Part::Extra(left) => {
                taken = rest.len().min(usize::from(left));
                match left - u16::try_from(taken).unwrap_or(left) {
                    0 => self.after(FEXTRA),
                    left => Part::Extra(left),
                }
            }
            part @ (Part::Name | Part::Comment) => {
                let end = rest.iter().position(|&b| b == 0);
                taken = end.map_or(rest.len(), |end| end + 1);
                let done = if part == Part::Name { FNAME } else { FCOMMENT };
                if end.is_some() { self.after(done) } else { part }
            }
            Part::Checksum(None) => Part::Checksum(Some(byte)),
            Part::Checksum(Some(low)) => {
                // The low 16 bits of the CRC-32 of everything before them.
                if [low, byte] != self.crc.value().to_le_bytes()[..2] {
                    return Err(GzipError::Header);
                }
                Part::End
            }
            Part::End => {
                taken = 0;
                Part::End
            }
        };
        if !in_checksum {
            self.crc.update(&rest[..taken]);
        }
        Ok(taken)
    }

    fn fixed(&mut self, at: u8, byte: u8) -> Result<Part, GzipError> {
        if START.get(usize::from(at)).is_some_and(|&expected| expected != byte) {
            return Err(GzipError::Header);
        }
        if at == FLAGS_AT {
            if byte & RESERVED != 0 {
                return Err(GzipError::Header);
            }
            self.flags = byte;
        }
        Ok(if at + 1 < FIXED_LEN { Part::Fixed(at + 1) } else { self.after(0) })
    }

    /// The part that follows the field of the flag `done` (0 for the fixed part), in the order of the format.
    fn after(&self, done: u8) -> Part {
        let order = [
            (FEXTRA, Part::ExtraLen(None)),
            (FNAME, Part::Name),
            (FCOMMENT, Part::Comment),
            (FHCRC, Part::Checksum(None)),
        ];
        let start = order.iter().position(|&(flag, _)| flag == done).map_or(0, |at| at + 1);
        order[start..]
            .iter()
            .find(|(flag, _)| self.flags & flag != 0)
            .map_or(Part::End, |&(_, part)| part)
    }
}
