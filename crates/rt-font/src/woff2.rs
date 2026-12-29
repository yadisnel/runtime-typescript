//! WOFF 2.0 (W3C recommendation of 2022): the tables of a font in one stream of brotli.

use std::collections::BTreeMap;

use crate::FontError;
use crate::data::{Data, long, pad, put16, put32};
use crate::sfnt::{Font, Tag, is_flavor};
use crate::woff2_glyf::{self, Outlines};

pub(crate) const SIGNATURE: u32 = u32::from_be_bytes(*b"wOF2");
const HEADER: usize = 48;
/// The tables that a byte names, in the order of the recommendation.
const KNOWN: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm", b"glyf", b"loca",
    b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern", b"LTSH", b"PCLT", b"VDMX", b"vhea",
    b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC", b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL",
    b"SVG ", b"sbix", b"acnt", b"avar", b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar",
    b"gvar", b"hsty", b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];
/// The number of a table that has its name written.
const NAMED: u8 = 63;
/// The most bytes of the tables of a font: more is a file made to fill the memory.
const MOST: usize = 256 << 20;
const QUALITY: u8 = 11;
/// 2 to this power is over the size of the fonts of the web.
const WINDOW_BITS: u8 = 22;

/// A table in the stream.
struct Entry {
    tag: Tag,
    is_transformed: bool,
    length: usize,
    /// The length of the table once it is as in a font.
    whole: usize,
}

pub(crate) fn read(bytes: &[u8]) -> Result<Font, FontError> {
    parts(Data(bytes)).filter(|font| is_flavor(font.flavor)).ok_or(FontError::Broken(*b"wOF2"))
}

fn parts(data: Data<'_>) -> Option<Font> {
    let (entries, at) = directory(data)?;
    let total = entries.iter().try_fold(0_usize, |total, entry| total.checked_add(entry.length))?;
    let wholes = entries.iter().try_fold(0_usize, |total, entry| total.checked_add(entry.whole))?;
    if total.max(wholes) > MOST {
        return None;
    }
    let stream = rt_brotli::decompress(data.bytes(at, data.long(20)?)?, u64::try_from(total).ok()?).ok()?;
    let (mut tables, mut transformed, mut from) = (BTreeMap::new(), BTreeMap::new(), 0);
    for entry in entries {
        let table = stream.get(from..from + entry.length)?;
        from += entry.length;
        let to = if entry.is_transformed { &mut transformed } else { &mut tables };
        to.insert(entry.tag, table.to_vec());
    }
    if let Some(glyf) = transformed.get(b"glyf") {
        let Outlines { glyf, loca, lefts } = woff2_glyf::outlines(Data(glyf))?;
        if let Some(hmtx) = transformed.get(b"hmtx") {
            let count = Data(tables.get(b"hhea")?).index(34)?;
            tables.insert(*b"hmtx", woff2_glyf::metrics(Data(hmtx), count, &lefts)?);
        }
        tables.insert(*b"glyf", glyf);
        tables.insert(*b"loca", loca);
    }
    Some(Font { flavor: data.u32(4)?, tables })
}

/// The tables of the file, and where their stream starts.
fn directory(data: Data<'_>) -> Option<(Vec<Entry>, usize)> {
    let (mut entries, mut at) = (Vec::new(), HEADER);
    for _ in 0..data.index(12)? {
        let flags = data.u8(at)?;
        at += 1;
        let (number, version) = (flags & 63, flags >> 6);
        let tag = if number == NAMED {
            at += 4;
            *data.bytes(at - 4, 4)?.first_chunk()?
        } else {
            **KNOWN.get(usize::from(number))?
        };
        let whole = base128(data, &mut at)?;
        // The outlines are transformed with the version 0, and as they are with the 3. The rest, the other way round.
        let is_outlines = matches!(&tag, b"glyf" | b"loca");
        let is_transformed = match (is_outlines, version) {
            (true, 0) => true,
            (true, 3) | (false, 0) => false,
            (false, 1) if &tag == b"hmtx" => true,
            _ => return None,
        };
        let length = if is_transformed { base128(data, &mut at)? } else { whole };
        entries.push(Entry { tag, is_transformed, length, whole });
    }
    Some((entries, at))
}

/// A number with 7 bits in each byte, whose first bit says that another one follows.
fn base128(data: Data<'_>, at: &mut usize) -> Option<usize> {
    let mut value: u32 = 0;
    for place in 0..5 {
        let byte = data.u8(*at)?;
        *at += 1;
        if (place == 0 && byte == 0x80) || value >> 25 != 0 {
            return None;
        }
        value = value << 7 | u32::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return usize::try_from(value).ok();
        }
    }
    None
}

fn put_base128(out: &mut Vec<u8>, value: usize) {
    let groups = (0..5).rev().map(|place| value >> (7 * place) & 0x7F);
    let groups: Vec<usize> = groups.skip_while(|group| *group == 0).collect();
    let last = groups.len().saturating_sub(1);
    for (place, group) in groups.iter().enumerate() {
        out.push(u8::try_from(*group).unwrap_or_default() | if place < last { 0x80 } else { 0 });
    }
    if groups.is_empty() {
        out.push(0);
    }
}

impl Font {
    /// The file of the font in WOFF2.
    #[must_use]
    pub fn woff2(&self) -> Vec<u8> {
        let (mut directory, mut stream) = (Vec::new(), Vec::new());
        let sfnt = Self { flavor: self.flavor, tables: self.tables.clone() }.without_adjustment();
        // `loca` goes right after `glyf`, as the recommendation asks for.
        let after = |tag: &Tag| if tag == b"loca" { (*b"glyf", 1) } else { (*tag, 0) };
        let mut tables: Vec<(&Tag, &Vec<u8>)> = sfnt.tables.iter().collect();
        tables.sort_by_key(|(tag, _)| after(tag));
        for (tag, table) in &tables {
            let number = KNOWN.iter().position(|known| known == tag).and_then(|place| u8::try_from(place).ok());
            let version = if matches!(*tag, b"glyf" | b"loca") { 3 << 6 } else { 0 };
            directory.push(number.unwrap_or(NAMED) | version);
            if number.is_none() {
                directory.extend_from_slice(*tag);
            }
            put_base128(&mut directory, table.len());
            stream.extend_from_slice(table);
        }
        let mut encoder = rt_brotli::Compressor::new(QUALITY, WINDOW_BITS);
        encoder.set_size_hint(stream.len());
        encoder.set_font_mode();
        let mut packed = Vec::new();
        encoder.feed(&stream, &mut packed);
        encoder.finish(&mut packed);
        let whole = tables.iter().map(|(_, table)| table.len().next_multiple_of(4) + 16).sum::<usize>() + 12;
        let mut out = Vec::new();
        put32(&mut out, SIGNATURE);
        put32(&mut out, self.flavor);
        put32(&mut out, long((HEADER + directory.len() + packed.len()).next_multiple_of(4)));
        put16(&mut out, u16::try_from(tables.len()).unwrap_or(u16::MAX));
        put16(&mut out, 0);
        put32(&mut out, long(whole));
        put32(&mut out, long(packed.len()));
        // The version, and no metadata and no private block.
        put32(&mut out, 1 << 16);
        out.resize(HEADER, 0);
        out.extend_from_slice(&directory);
        out.extend_from_slice(&packed);
        pad(&mut out, 4);
        out
    }

    /// The same tables, with `head` saying that the file has lost its signature. The browser makes the sum again.
    fn without_adjustment(mut self) -> Self {
        /// Where `head` has its flags, and the one of a font that a lossless process changed.
        const FLAGS: usize = 16;
        const LOSSLESS: u8 = 1 << 3;
        if let Some(flags) = self.tables.get_mut(b"head").and_then(|head| head.get_mut(FLAGS)) {
            *flags |= LOSSLESS;
        }
        self.tables.remove(b"DSIG");
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{base128, put_base128};
    use crate::data::Data;

    #[test]
    fn a_number_comes_back_from_its_bytes() {
        for value in [0, 1, 127, 128, 16_383, 16_384, 0x0FFF_FFFF, 0xFFFF_FFFF] {
            let (mut bytes, mut at) = (Vec::new(), 0);
            put_base128(&mut bytes, value);
            assert_eq!((base128(Data(&bytes), &mut at), at), (Some(value), bytes.len()));
        }
    }

    #[test]
    fn a_number_that_is_too_long_is_refused() {
        for bytes in [&[0x80, 1][..], &[0xFF, 0xFF, 0xFF, 0xFF, 0x7F], &[0x81], &[0x81, 0x80, 0x80, 0x80, 0x80, 0]] {
            assert_eq!(base128(Data(bytes), &mut 0), None, "{bytes:?}");
        }
    }
}
