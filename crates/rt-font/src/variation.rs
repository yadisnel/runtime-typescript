//! How the numbers of a font change along its axes, without the ones of the glyphs that are not kept.
//!
//! A store has groups of rows, and each number that varies has the place of its row. The rows that nobody uses turn
//! into zeros, so every place is the same as before.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::data::{Data, Work};
use crate::layout::Rows;

/// Where `HVAR` and `VVAR` say the store and the places of what varies in each glyph: the widths, the sides and, in
/// `VVAR`, the origins.
const STORE: usize = 4;
const PLACES: Range<usize> = 8..24;
/// The place of the store in `GDEF`, which it has from its version 1.3, and that of the carets of the ligatures.
const STORE_OF_GLYPHS: usize = 14;
const CARETS: usize = 8;
const LONG_ROWS: u16 = 0x8000;

/// The rows of the store at `store` that `rows` does not have, as zeros.
fn without_rows(table: Data<'_>, out: &mut [u8], store: usize, rows: &Rows) -> Option<()> {
    let mut work = Work::new();
    for group in 0..table.u16(store + 6)? {
        let offset = table.long(store + 8 + 4 * usize::from(group))?;
        if offset == 0 {
            continue;
        }
        let at = store + offset;
        let (count, words, regions) = (table.u16(at)?, table.u16(at + 2)?, table.index(at + 4)?);
        let (is_long, words) = (words & LONG_ROWS != 0, usize::from(words & !LONG_ROWS));
        // The first numbers of a row have twice the bytes of the others.
        let size = (regions + words) * if is_long { 2 } else { 1 };
        let first = at + 6 + 2 * regions;
        work.take((1 + size) * usize::from(count))?;
        for row in (0..count).filter(|row| !rows.contains(&(group, *row))) {
            let from = first + size * usize::from(row);
            out.get_mut(from..from + size)?.fill(0);
        }
    }
    Some(())
}

/// The rows that a table of places gives to `kept`; the glyphs after its end have the last one.
fn places(table: Data<'_>, at: usize, kept: &BTreeSet<u16>, rows: &mut Rows) -> Option<()> {
    let (is_long, format) = (table.u8(at)? == 1, table.u8(at + 1)?);
    let (count, first) = if is_long { (table.long(at + 2)?, at + 6) } else { (table.index(at + 2)?, at + 4) };
    let size = usize::from(format >> 4 & 3) + 1;
    let bits = u32::from(format & 0x0F) + 1;
    for glyph in kept {
        let Some(place) = usize::from(*glyph).min(count.wrapping_sub(1)).checked_mul(size).filter(|_| count > 0) else {
            continue;
        };
        let bytes = table.bytes(first + place, size)?;
        let entry = bytes.iter().fold(0_u32, |value, byte| value << 8 | u32::from(*byte));
        rows.insert((u16::try_from(entry >> bits).ok()?, u16::try_from(entry & ((1 << bits) - 1)).ok()?));
    }
    Some(())
}

/// `HVAR` or `VVAR` with the rows of `kept`.
pub(crate) fn metrics(table: Data<'_>, kept: &BTreeSet<u16>) -> Option<Vec<u8>> {
    let mut rows = Rows::new();
    // The tables of places start after the header, whose length is one of these.
    let store = table.long(STORE)?;
    let end = PLACES.step_by(4).filter_map(|at| table.long(at)).chain([store]).filter(|at| *at != 0).min()?;
    for at in PLACES.step_by(4).filter(|at| at + 4 <= end) {
        let offset = table.long(at)?;
        if offset != 0 {
            places(table, offset, kept, &mut rows)?;
        } else if at == PLACES.start {
            // Without places, the widths are the first group, with a row for each glyph.
            rows.extend(kept.iter().map(|glyph| (0, *glyph)));
        }
    }
    let mut out = table.0.to_vec();
    without_rows(table, &mut out, store, &rows)?;
    Some(out)
}

/// `GDEF` with the rows that `GPOS` uses, and those of the carets of its ligatures.
pub(crate) fn definitions(table: Data<'_>, rows: &Rows) -> Option<Vec<u8>> {
    let mut out = table.0.to_vec();
    if table.u32(0)? < 0x0001_0003 || table.long(STORE_OF_GLYPHS)? == 0 {
        return Some(out);
    }
    let (mut rows, mut work) = (rows.clone(), Work::new());
    let carets = table.index(CARETS)?;
    if carets != 0 {
        for place in 0..table.index(carets + 2)? {
            let ligature = carets + table.index(carets + 4 + 2 * place)?;
            work.take(0)?;
            for place in 0..table.index(ligature)? {
                work.take(0)?;
                let caret = ligature + table.index(ligature + 2 + 2 * place)?;
                if table.u16(caret)? == 3 {
                    let own = caret + table.index(caret + 4)?;
                    rows.insert((table.u16(own)?, table.u16(own + 2)?));
                }
            }
        }
    }
    without_rows(table, &mut out, table.long(STORE_OF_GLYPHS)?, &rows)?;
    Some(out)
}
