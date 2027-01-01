//! The outlines of PostScript: the tables `CFF ` and `CFF2`.
//!
//! The table points to its parts from its start, so each part stays where it was. The programs that are not kept go
//! away, the rest move up inside their part, and the bytes that are left are zeros, which take nothing once packed.

use std::collections::{BTreeMap, BTreeSet};

use crate::charstring::{Calls, Subroutines};
use crate::data::Data;

/// The operators of a dictionary that lead to another part. Those of two bytes have 12 as the first one.
const PROGRAMS: u16 = 17;
const PRIVATE: u16 = 18;
const SUBROUTINES: u16 = 19;
const FONTS: u16 = 12 << 8 | 0x24;
const FONT_OF_GLYPH: u16 = 12 << 8 | 0x25;
/// The most fonts of a table: a byte says the one of each glyph.
const MOST_FONTS: usize = 256;
/// What ends a glyph, and a subroutine.
const END: u8 = 14;
const RETURN: u8 = 11;

/// A list of pieces of data.
pub(crate) struct Index {
    pub start: usize,
    pub count: usize,
    offsets: usize,
    size: usize,
    /// Where the bytes start, less one: the first offset is 1.
    base: usize,
    end: usize,
}

impl Index {
    const fn empty(start: usize, end: usize) -> Self {
        Self { start, count: 0, offsets: end, size: 1, base: end, end }
    }

    /// Reads the list at `start`. Its count has 32 bits in `CFF2`.
    fn at(table: Data<'_>, start: usize, is_second: bool) -> Option<Self> {
        let count = if is_second { table.long(start)? } else { table.index(start)? };
        let offsets = start + if is_second { 5 } else { 3 };
        if count == 0 {
            return Some(Self::empty(start, offsets - 1));
        }
        let size = usize::from(table.u8(offsets - 1)?);
        if !(1..=4).contains(&size) {
            return None;
        }
        let base = offsets.checked_add(count.checked_add(1)?.checked_mul(size)?)? - 1;
        let mut index = Self { start, count, offsets, size, base, end: 0 };
        index.end = base + index.offset(table, count)?;
        table.bytes(start, index.end - start).map(|_| index)
    }

    fn offset(&self, table: Data<'_>, place: usize) -> Option<usize> {
        let bytes = table.bytes(self.offsets + place * self.size, self.size)?;
        Some(bytes.iter().fold(0, |value, byte| value << 8 | usize::from(*byte)))
    }

    pub fn get<'a>(&self, table: Data<'a>, place: usize) -> Option<&'a [u8]> {
        if place >= self.count {
            return None;
        }
        table.0.get(self.base + self.offset(table, place)?..self.base + self.offset(table, place + 1)?)
    }

    /// Writes the list over itself in `out`, with `other` in place of each piece that is not kept.
    fn cut(&self, table: Data<'_>, out: &mut [u8], other: &[u8], is_kept: impl Fn(usize) -> bool) -> Option<()> {
        let mut data = Vec::new();
        let mut offsets = vec![1_usize];
        for place in 0..self.count {
            let own = self.get(table, place)?;
            data.extend_from_slice(if is_kept(place) || own.len() < other.len() { own } else { other });
            offsets.push(1 + data.len());
        }
        if self.count == 0 {
            return Some(());
        }
        for (place, offset) in offsets.iter().enumerate() {
            let at = self.offsets + place * self.size;
            let bytes = offset.to_be_bytes();
            out.get_mut(at..at + self.size)?.copy_from_slice(&bytes[bytes.len() - self.size..]);
        }
        let place = out.get_mut(self.base + 1..self.end)?;
        // No piece grows, so they fit where they were.
        let (used, rest) = place.split_at_mut_checked(data.len())?;
        used.copy_from_slice(&data);
        rest.fill(0);
        Some(())
    }
}

/// The whole numbers before `operator` in a dictionary.
fn operands(dictionary: &[u8], operator: u16) -> Option<Vec<usize>> {
    let data = Data(dictionary);
    let (mut at, mut values) = (0, Vec::new());
    while at < dictionary.len() {
        let byte = dictionary[at];
        at += 1;
        match byte {
            28 => {
                values.push(data.i16(at).map(i32::from)?);
                at += 2;
            }
            29 => {
                values.push(data.u32(at)?.cast_signed());
                at += 4;
            }
            30 => {
                while data.u8(at)? & 0x0F != 0x0F {
                    at += 1;
                }
                at += 1;
                values.push(0);
            }
            32..=246 => values.push(i32::from(byte) - 139),
            247..=250 => {
                values.push((i32::from(byte) - 247) * 256 + i32::from(data.u8(at)?) + 108);
                at += 1;
            }
            251..=254 => {
                values.push(-(i32::from(byte) - 251) * 256 - i32::from(data.u8(at)?) - 108);
                at += 1;
            }
            _ => {
                let mut own = u16::from(byte);
                if byte == 12 {
                    own = 12 << 8 | u16::from(data.u8(at)?);
                    at += 1;
                }
                if own == operator {
                    return values.into_iter().map(|value| usize::try_from(value).ok()).collect();
                }
                values.clear();
            }
        }
    }
    None
}

/// The lists of a table.
struct Lists {
    programs: Index,
    global: Index,
    /// The subroutines of each of its fonts. Most tables have one.
    local: Vec<Index>,
    /// Where it says the font of each glyph.
    font_of_glyph: Option<usize>,
}

impl Lists {
    fn read(table: Data<'_>, is_second: bool) -> Option<Self> {
        let start = usize::from(table.u8(2)?);
        let (top, global) = if is_second {
            let length = table.index(3)?;
            (table.bytes(start, length)?, Index::at(table, start + length, true)?)
        } else {
            let names = Index::at(table, start, false)?;
            let tops = Index::at(table, names.end, false)?;
            let strings = Index::at(table, tops.end, false)?;
            (tops.get(table, 0)?, Index::at(table, strings.end, false)?)
        };
        let programs = Index::at(table, *operands(top, PROGRAMS)?.first()?, is_second)?;
        let local = match operands(top, FONTS) {
            Some(at) => {
                let fonts = Index::at(table, *at.first()?, is_second).filter(|fonts| fonts.count <= MOST_FONTS)?;
                let own = |font| subroutines(table, fonts.get(table, font)?, is_second);
                (0..fonts.count).map(own).collect::<Option<_>>()?
            }
            None => vec![subroutines(table, top, is_second)?],
        };
        let font_of_glyph = operands(top, FONT_OF_GLYPH).and_then(|at| at.first().copied());
        Some(Self { programs, global, local, font_of_glyph })
    }

    /// The number of the font of a glyph.
    fn font(&self, table: Data<'_>, glyph: u16) -> Option<usize> {
        let Some(at) = self.font_of_glyph else { return Some(0) };
        match table.u8(at)? {
            0 => table.u8(at + 1 + usize::from(glyph)).map(usize::from),
            3 => {
                // The ranges are in order, and the one of the glyph is the last that starts at it or before.
                let (mut low, mut high) = (0, table.index(at + 1)?);
                while low < high {
                    let middle = low + (high - low) / 2;
                    if table.u16(at + 3 + 3 * middle)? <= glyph { low = middle + 1 } else { high = middle }
                }
                table.u8(at + 3 + 3 * low.checked_sub(1)? + 2).map(usize::from)
            }
            _ => None,
        }
    }

    /// The subroutines that the kept glyphs call.
    fn calls(&self, table: Data<'_>, kept: &BTreeSet<u16>) -> Option<Calls> {
        let mut calls = Calls::default();
        for glyph in kept {
            let program = self.programs.get(table, usize::from(*glyph))?;
            let local = self.local.get(self.font(table, *glyph)?)?;
            calls.glyph(table, program, &Subroutines { global: &self.global, local })?;
        }
        Some(calls)
    }
}

/// The subroutines of a dictionary, which may have none.
fn subroutines(table: Data<'_>, dictionary: &[u8], is_second: bool) -> Option<Index> {
    let Some(private) = operands(dictionary, PRIVATE) else { return Some(Index::empty(0, 0)) };
    let [size, start] = *private.as_chunks::<2>().0.first()?;
    let Some(at) = operands(table.bytes(start, size)?, SUBROUTINES) else { return Some(Index::empty(0, 0)) };
    Index::at(table, start.checked_add(*at.first()?)?, is_second)
}

/// The table with the programs of `kept`, and with the subroutines that they call.
pub(crate) fn cut(table: Data<'_>, kept: &BTreeSet<u16>) -> Option<Vec<u8>> {
    let is_second = table.u8(0)? == 2;
    let lists = Lists::read(table, is_second)?;
    let mut out = table.0.to_vec();
    let Some(calls) = lists.calls(table, kept) else {
        // The programs say something that is not read, so only what no glyph calls for sure goes away: the glyphs of a
        // variable font, and nothing in one whose letters are made of others by their names.
        if is_second {
            lists.programs.cut(table, &mut out, &[], |glyph| is_in(kept, glyph))?;
        }
        return Some(out);
    };
    let end: &[u8] = if is_second { &[] } else { &[END] };
    lists.programs.cut(table, &mut out, end, |glyph| is_in(kept, glyph))?;
    let back: &[u8] = if is_second { &[] } else { &[RETURN] };
    lists.global.cut(table, &mut out, back, |number| calls.global.contains(&number))?;
    // Several fonts may have the same list.
    let local: BTreeMap<usize, &Index> = lists.local.iter().map(|local| (local.start, local)).collect();
    for local in local.values() {
        local.cut(table, &mut out, back, |number| calls.local.contains(&(local.start, number)))?;
    }
    Some(out)
}

fn is_in(kept: &BTreeSet<u16>, glyph: usize) -> bool {
    u16::try_from(glyph).is_ok_and(|glyph| kept.contains(&glyph))
}
