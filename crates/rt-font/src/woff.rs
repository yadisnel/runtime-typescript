//! WOFF 1.0: the tables of a font, each one with zlib or as it is.

use std::collections::BTreeMap;

use rt_deflate::zlib::ZlibDecoder;

use crate::FontError;
use crate::data::{Data, Work};
use crate::sfnt::{Font, is_flavor};

pub(crate) const SIGNATURE: u32 = u32::from_be_bytes(*b"wOFF");
const HEADER: usize = 44;
const RECORD: usize = 20;

pub(crate) fn read(bytes: &[u8]) -> Result<Font, FontError> {
    tables(Data(bytes)).filter(|font| is_flavor(font.flavor)).ok_or(FontError::Broken(*b"wOFF"))
}

fn tables(data: Data<'_>) -> Option<Font> {
    let (mut tables, mut work) = (BTreeMap::new(), Work::new());
    for place in 0..data.index(12)? {
        let at = HEADER + place * RECORD;
        let (packed, whole) = (data.long(at + 8)?, data.long(at + 12)?);
        work.take(whole.max(packed))?;
        let kept = data.bytes(data.long(at + 4)?, packed)?;
        let table = if packed < whole { unpacked(kept, whole)? } else { kept.to_vec() };
        if table.len() != whole {
            return None;
        }
        tables.insert(*data.bytes(at, 4)?.first_chunk()?, table);
    }
    Some(Font { flavor: data.u32(4)?, tables })
}

/// The table of `whole` bytes in `packed`.
fn unpacked(packed: &[u8], whole: usize) -> Option<Vec<u8>> {
    let (mut decoder, mut table) = (ZlibDecoder::with_limit(u64::try_from(whole).ok()?), Vec::new());
    decoder.feed(packed, &mut table).ok()?;
    decoder.is_done().then_some(table)
}
