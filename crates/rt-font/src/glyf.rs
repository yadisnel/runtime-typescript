//! The outlines of TrueType and how they vary, without the glyphs that are not kept.

use std::collections::BTreeSet;

use crate::closure::Rule;
use crate::data::{Data, pad, put32};
use crate::woff2_glyf::{has_more, put_place, rest_of_part};

/// Offsets of 32 bits, or of 16 with half of their value.
#[derive(Clone, Copy)]
struct Places<'a> {
    table: Data<'a>,
    is_long: bool,
}

impl Places<'_> {
    fn get(self, place: usize) -> Option<usize> {
        if self.is_long { self.table.long(4 * place) } else { self.table.index(2 * place).map(|half| 2 * half) }
    }

    /// The bytes of a glyph in `data`.
    fn slice(self, data: Data<'_>, glyph: u16) -> Option<&[u8]> {
        let (from, to) = (self.get(usize::from(glyph))?, self.get(usize::from(glyph) + 1)?);
        data.0.get(from..to)
    }
}

/// The outlines of a font.
pub(crate) struct Outlines<'a> {
    glyf: Data<'a>,
    places: Places<'a>,
    count: u16,
}

impl<'a> Outlines<'a> {
    pub fn new(glyf: Data<'a>, loca: Data<'a>, is_long: bool, count: u16) -> Self {
        Self { glyf, places: Places { table: loca, is_long }, count }
    }

    /// The parts of the glyphs that are made of others.
    pub fn parts(&self) -> Option<Vec<Rule>> {
        let mut rules = Vec::new();
        for glyph in 0..self.count {
            let outline = Data(self.places.slice(self.glyf, glyph)?);
            if outline.i16(0).is_none_or(|contours| contours >= 0) {
                continue;
            }
            let (mut at, mut gives) = (10, Vec::new());
            loop {
                let flags = outline.u16(at)?;
                gives.push(outline.u16(at + 2)?);
                at += 2 + rest_of_part(flags);
                if !has_more(flags) {
                    break;
                }
            }
            rules.push(Rule { needs: vec![glyph], gives });
        }
        Some(rules)
    }

    /// `glyf` and `loca` with the outlines of `kept`.
    pub fn cut(&self, kept: &BTreeSet<u16>) -> Option<(Vec<u8>, Vec<u8>)> {
        let (mut glyf, mut loca) = (Vec::new(), Vec::new());
        put_place(&mut loca, 0, self.places.is_long)?;
        for glyph in 0..self.count {
            if kept.contains(&glyph) {
                glyf.extend_from_slice(self.places.slice(self.glyf, glyph)?);
                pad(&mut glyf, 2);
            }
            put_place(&mut loca, glyf.len(), self.places.is_long)?;
        }
        Some((glyf, loca))
    }
}

/// `gvar` with the variations of `kept`.
pub(crate) fn variations(table: Data<'_>, kept: &BTreeSet<u16>) -> Option<Vec<u8>> {
    const HEADER: usize = 20;
    let (axes, shared, count) = (table.index(4)?, table.index(6)?, table.u16(12)?);
    let tuples = table.bytes(table.long(8)?, 2 * axes * shared)?;
    let places = Places { table: table.from(HEADER)?, is_long: table.u16(14)? & 1 != 0 };
    let data = table.from(table.long(16)?)?;
    let (mut offsets, mut out) = (Vec::new(), Vec::new());
    put_place(&mut offsets, 0, places.is_long)?;
    for glyph in 0..count {
        if kept.contains(&glyph) {
            out.extend_from_slice(places.slice(data, glyph)?);
            pad(&mut out, 2);
        }
        put_place(&mut offsets, out.len(), places.is_long)?;
    }
    let mut whole = table.bytes(0, 8)?.to_vec();
    put32(&mut whole, u32::try_from(HEADER + offsets.len()).ok()?);
    whole.extend_from_slice(table.bytes(12, 4)?);
    put32(&mut whole, u32::try_from(HEADER + offsets.len() + tuples.len()).ok()?);
    whole.extend_from_slice(&offsets);
    whole.extend_from_slice(tuples);
    whole.extend_from_slice(&out);
    Some(whole)
}
