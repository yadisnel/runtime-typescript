//! A font as its tables, and the file that a system reads: TrueType or OpenType.

use std::collections::BTreeMap;

use crate::FontError;
use crate::data::{Data, Work, long, pad, put16, put32};

/// The name of a table.
pub(crate) type Tag = [u8; 4];

/// The kinds of outlines: of TrueType, with its old name of macOS, and of PostScript.
const TRUE_TYPE: u32 = 0x0001_0000;
const APPLE: u32 = u32::from_be_bytes(*b"true");
const POST_SCRIPT: u32 = u32::from_be_bytes(*b"OTTO");
const COLLECTION: u32 = u32::from_be_bytes(*b"ttcf");
const HEADER: usize = 12;
const RECORD: usize = 16;
/// Where `head` has what makes the sum of the file [`WHOLE`].
const ADJUSTMENT: usize = 8;
const WHOLE: u32 = 0xB1B0_AFBA;

/// The tables of a font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    pub(crate) flavor: u32,
    pub(crate) tables: BTreeMap<Tag, Vec<u8>>,
}

pub(crate) fn is_flavor(flavor: u32) -> bool {
    [TRUE_TYPE, APPLE, POST_SCRIPT].contains(&flavor)
}

impl Font {
    /// Reads the file of a font: TrueType, OpenType, WOFF or WOFF2.
    ///
    /// # Errors
    ///
    /// What is wrong with the file.
    pub fn read(bytes: &[u8]) -> Result<Self, FontError> {
        let kind = Data(bytes).u32(0).ok_or(FontError::NotAFont)?;
        let font = match kind {
            crate::woff::SIGNATURE => crate::woff::read(bytes)?,
            crate::woff2::SIGNATURE => crate::woff2::read(bytes)?,
            COLLECTION => return Err(FontError::Collection),
            _ if is_flavor(kind) => Self::of_sfnt(bytes)?,
            _ => return Err(FontError::NotAFont),
        };
        for needed in [b"cmap", b"head", b"hhea", b"hmtx", b"maxp"] {
            font.need(*needed)?;
        }
        Ok(font)
    }

    fn of_sfnt(bytes: &[u8]) -> Result<Self, FontError> {
        let data = Data(bytes);
        let read = || {
            let (mut tables, mut work) = (BTreeMap::new(), Work::new());
            for place in 0..data.index(4)? {
                let at = HEADER + place * RECORD;
                let tag = *data.bytes(at, 4)?.first_chunk()?;
                let length = data.long(at + 12)?;
                work.take(length)?;
                tables.insert(tag, data.bytes(data.long(at + 8)?, length)?.to_vec());
            }
            Some(Self { flavor: data.u32(0)?, tables })
        };
        read().ok_or(FontError::Broken(*b"sfnt"))
    }

    pub(crate) fn table(&self, tag: Tag) -> Option<Data<'_>> {
        self.tables.get(&tag).map(|bytes| Data(bytes))
    }

    pub(crate) fn need(&self, tag: Tag) -> Result<Data<'_>, FontError> {
        self.table(tag).ok_or(FontError::Broken(tag))
    }

    /// How many glyphs it has.
    pub(crate) fn glyphs(&self) -> Result<u16, FontError> {
        self.need(*b"maxp")?.u16(4).ok_or(FontError::Broken(*b"maxp"))
    }

    /// The file of the font in TrueType or OpenType.
    #[must_use]
    pub fn sfnt(&self) -> Vec<u8> {
        let count = self.tables.len();
        let mut out = Vec::new();
        put32(&mut out, self.flavor);
        let power = count.max(1).ilog2();
        let search = RECORD << power;
        for value in [count, search, power as usize, count * RECORD - search.min(count * RECORD)] {
            put16(&mut out, u16::try_from(value).unwrap_or(u16::MAX));
        }
        let mut body = Vec::new();
        let start = HEADER + count * RECORD;
        let mut head = None;
        for (tag, table) in &self.tables {
            let at = body.len();
            body.extend_from_slice(table);
            pad(&mut body, 4);
            if tag == b"head" && table.len() >= ADJUSTMENT + 4 {
                body[at + ADJUSTMENT..at + ADJUSTMENT + 4].fill(0);
                head = Some(start + at + ADJUSTMENT);
            }
            out.extend_from_slice(tag);
            put32(&mut out, sum(&body[at..]));
            put32(&mut out, long(start + at));
            put32(&mut out, long(table.len()));
        }
        out.extend_from_slice(&body);
        if let Some(at) = head {
            let adjustment = WHOLE.wrapping_sub(sum(&out));
            out[at..at + 4].copy_from_slice(&adjustment.to_be_bytes());
        }
        out
    }
}

/// The sum of the words of `bytes`, whose length is a multiple of 4.
fn sum(bytes: &[u8]) -> u32 {
    bytes.as_chunks::<4>().0.iter().fold(0, |sum, word| sum.wrapping_add(u32::from_be_bytes(*word)))
}
