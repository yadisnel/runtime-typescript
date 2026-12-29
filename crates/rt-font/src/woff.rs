//! WOFF 1.0: the tables of a font, each one with zlib or as it is.

use std::collections::BTreeMap;

use crate::FontError;
use crate::data::Data;
use crate::sfnt::{Font, is_flavor};

pub(crate) const SIGNATURE: u32 = u32::from_be_bytes(*b"wOFF");
const HEADER: usize = 44;
const RECORD: usize = 20;

pub(crate) fn read(bytes: &[u8]) -> Result<Font, FontError> {
    tables(Data(bytes)).filter(|font| is_flavor(font.flavor)).ok_or(FontError::Broken(*b"wOFF"))
}

fn tables(data: Data<'_>) -> Option<Font> {
    let mut tables = BTreeMap::new();
    for place in 0..data.index(12)? {
        let at = HEADER + place * RECORD;
        let (packed, whole) = (data.long(at + 8)?, data.long(at + 12)?);
        let kept = data.bytes(data.long(at + 4)?, packed)?;
        let table = if packed < whole { rt_deflate::zlib::decompress(kept).ok()?.0 } else { kept.to_vec() };
        if table.len() != whole {
            return None;
        }
        tables.insert(*data.bytes(at, 4)?.first_chunk()?, table);
    }
    Some(Font { flavor: data.u32(4)?, tables })
}
