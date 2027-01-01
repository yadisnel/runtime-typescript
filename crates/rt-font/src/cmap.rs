//! The table `cmap`: the glyph of each character.

use std::collections::{BTreeMap, BTreeSet};

use crate::closure::Rule;
use crate::data::{Data, Work, long, put16, put32};

const UNICODE: u16 = 0;
const WINDOWS: u16 = 3;
/// Where the old fonts of symbols have their characters.
const SYMBOLS: u32 = 0xF000;
const LAST: u32 = 0xFFFF;

/// The characters of a font.
pub(crate) struct Characters<'a> {
    map: Data<'a>,
    is_symbols: bool,
    /// The glyphs of a character that a selector follows.
    variations: Option<Data<'a>>,
}

/// How good a map is: the ones with every character go first.
fn rank(platform: u16, encoding: u16) -> u8 {
    match (platform, encoding) {
        (WINDOWS, 10) => 6,
        (UNICODE, 4 | 6) => 5,
        (WINDOWS, 1) => 4,
        (UNICODE, 0..=3) => 3,
        (WINDOWS, 0) => 2,
        (1, 0) => 1,
        _ => 0,
    }
}

impl<'a> Characters<'a> {
    pub fn of(table: Data<'a>) -> Option<Self> {
        let mut best: Option<(u8, Data<'_>, bool)> = None;
        let mut variations = None;
        for place in 0..table.index(2)? {
            let at = 4 + 8 * place;
            let (platform, encoding) = (table.u16(at)?, table.u16(at + 2)?);
            let Some(map) = table.from(table.long(at + 4)?) else { continue };
            if map.u16(0) == Some(14) {
                variations = map.long(2).and_then(|length| map.bytes(0, length)).map(Data);
                continue;
            }
            let rank = rank(platform, encoding);
            let is_read = matches!(map.u16(0), Some(0 | 4 | 6 | 10 | 12 | 13));
            if is_read && rank > 0 && best.is_none_or(|(other, ..)| rank > other) {
                best = Some((rank, map, (platform, encoding) == (WINDOWS, 0)));
            }
        }
        best.map(|(_, map, is_symbols)| Self { map, is_symbols, variations })
    }

    /// The glyph of a character, when the font has it.
    pub fn glyph(&self, character: char) -> Option<u16> {
        let code = u32::from(character);
        let own = lookup(self.map, code).filter(|glyph| *glyph != 0);
        if own.is_some() || !self.is_symbols || code > 0xFF {
            return own;
        }
        lookup(self.map, SYMBOLS + code).filter(|glyph| *glyph != 0)
    }

    /// The glyphs that a selector gives to `characters`; nothing when that part of the table is broken.
    pub fn selected(&self, characters: &BTreeSet<char>) -> Option<Vec<u16>> {
        let read = |table: Data<'_>| {
            let (mut glyphs, mut work) = (Vec::new(), Work::new());
            for place in 0..table.long(6)? {
                let own = table.long(10 + 11 * place + 7)?;
                if own == 0 {
                    continue;
                }
                let pairs = table.long(own)?;
                work.take(5 * pairs)?;
                for pair in 0..pairs {
                    let at = own + 4 + 5 * pair;
                    if char::from_u32(table.u24(at)?).is_some_and(|character| characters.contains(&character)) {
                        glyphs.push(table.u16(at + 3)?);
                    }
                }
            }
            Some(glyphs)
        };
        self.variations.map_or_else(|| Some(Vec::new()), read)
    }

    /// The table with only the characters of `glyphs`.
    pub fn table(&self, glyphs: &BTreeMap<char, u16>) -> Vec<u8> {
        let runs = runs(glyphs);
        let mut maps = Vec::new();
        let basic = basic(&runs);
        // The systems that read no other map need this one, unless it does not fit.
        if let Some(map) = &basic {
            maps.push((WINDOWS, 1, map.clone()));
        }
        if basic.is_none() || runs.iter().any(|run| run.last > LAST) {
            maps.push((WINDOWS, 10, whole(&runs)));
        }
        if let Some(Data(map)) = self.variations {
            maps.insert(0, (UNICODE, 5, map.to_vec()));
        }
        let mut out = Vec::new();
        put16(&mut out, 0);
        put16(&mut out, u16::try_from(maps.len()).unwrap_or_default());
        let mut at = 4 + 8 * maps.len();
        for (platform, encoding, map) in &maps {
            put16(&mut out, *platform);
            put16(&mut out, *encoding);
            put32(&mut out, long(at));
            at += map.len();
        }
        for (.., map) in &maps {
            out.extend_from_slice(map);
        }
        out
    }
}

fn lookup(map: Data<'_>, code: u32) -> Option<u16> {
    let place = usize::try_from(code).ok()?;
    match map.u16(0)? {
        0 => (place < 256).then(|| map.u8(6 + place).map(u16::from))?,
        4 => segments(map, u16::try_from(code).ok()?),
        6 => {
            let place = place.checked_sub(map.index(6)?)?;
            if place < map.index(8)? { map.u16(10 + 2 * place) } else { None }
        }
        10 => {
            let place = place.checked_sub(map.long(12)?)?;
            if place < map.long(16)? { map.u16(20 + 2 * place) } else { None }
        }
        format => groups(map, code, format == 13),
    }
}

/// Looks for a character in the segments of the format 4.
fn segments(map: Data<'_>, code: u16) -> Option<u16> {
    let double = map.index(6)? & !1;
    let (ends, starts) = (14, 16 + double);
    let place = (0..double).step_by(2).find(|place| map.u16(ends + place).is_some_and(|end| end >= code))?;
    let start = map.u16(starts + place)?;
    let delta = map.u16(starts + double + place)?;
    let at = starts + 2 * double + place;
    let offset = map.index(at)?;
    if code < start {
        return None;
    }
    if offset == 0 {
        return Some(code.wrapping_add(delta));
    }
    let glyph = map.u16(at + offset + 2 * usize::from(code - start))?;
    if glyph == 0 { None } else { Some(glyph.wrapping_add(delta)) }
}

/// Looks for a character in the groups of the formats 12 and 13; in the last one, a group has one glyph.
fn groups(map: Data<'_>, code: u32, is_same: bool) -> Option<u16> {
    let (mut low, mut high) = (0, map.long(12)?);
    while low < high {
        let middle = low + (high - low) / 2;
        let at = 16 + 12 * middle;
        if code < map.u32(at)? {
            high = middle;
        } else if code > map.u32(at + 4)? {
            low = middle + 1;
        } else {
            let further = if is_same { 0 } else { code - map.u32(at)? };
            return u16::try_from(map.u32(at + 8)?.checked_add(further)?).ok();
        }
    }
    None
}

/// Characters that follow each other, as their glyphs do.
struct Run {
    first: u32,
    last: u32,
    glyph: u16,
}

fn runs(glyphs: &BTreeMap<char, u16>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (character, glyph) in glyphs {
        let code = u32::from(*character);
        match runs.last_mut() {
            Some(run) if run.last + 1 == code && u32::from(run.glyph) + code - run.first == u32::from(*glyph) => {
                run.last = code;
            }
            _ => runs.push(Run { first: code, last: code, glyph: *glyph }),
        }
    }
    runs
}

/// The format 4, with the characters of 16 bits. Nothing when it does not fit in its length.
fn basic(runs: &[Run]) -> Option<Vec<u8>> {
    let mut segments: Vec<[u16; 3]> = Vec::new();
    for run in runs.iter().filter(|run| run.first < LAST) {
        let first = u16::try_from(run.first).ok()?;
        let last = u16::try_from(run.last.min(LAST - 1)).ok()?;
        segments.push([first, last, run.glyph.wrapping_sub(first)]);
    }
    segments.push([u16::MAX, u16::MAX, 1]);
    let count = u16::try_from(segments.len()).ok()?;
    let length = u16::try_from(16 + 8 * segments.len()).ok()?;
    let search = 2 << count.ilog2();
    let mut out = Vec::new();
    for value in [4, length, 0, 2 * count, search, u16::try_from(count.ilog2()).ok()?, 2 * count - search] {
        put16(&mut out, value);
    }
    for segment in &segments {
        put16(&mut out, segment[1]);
    }
    put16(&mut out, 0);
    for segment in &segments {
        put16(&mut out, segment[0]);
    }
    for segment in &segments {
        put16(&mut out, segment[2]);
    }
    out.resize(usize::from(length), 0);
    Some(out)
}

/// The format 12, with every character.
fn whole(runs: &[Run]) -> Vec<u8> {
    let mut out = Vec::new();
    put16(&mut out, 12);
    put16(&mut out, 0);
    for value in [long(16 + 12 * runs.len()), 0, long(runs.len())] {
        put32(&mut out, value);
    }
    for run in runs {
        for value in [run.first, run.last, u32::from(run.glyph)] {
            put32(&mut out, value);
        }
    }
    out
}

/// A rule that always gives `glyphs`.
pub(crate) fn always(glyphs: Vec<u16>) -> Rule {
    Rule { needs: Vec::new(), gives: glyphs }
}

#[cfg(test)]
mod tests {
    use super::{Data, basic, lookup, runs, whole};
    use std::collections::BTreeMap;

    #[test]
    fn a_written_map_gives_back_its_glyphs() {
        let glyphs: BTreeMap<char, u16> =
            [('a', 5), ('b', 6), ('c', 9), ('ñ', 2), ('\u{FFFD}', 7), ('😀', 300), ('😁', 301)].into();
        let runs = runs(&glyphs);
        let (small, large) = (basic(&runs).expect("it fits"), whole(&runs));
        for (character, glyph) in &glyphs {
            let code = u32::from(*character);
            assert_eq!(lookup(Data(&large), code), Some(*glyph), "{character}");
            assert_eq!(lookup(Data(&small), code), (code < 0xFFFF).then_some(*glyph), "{character}");
        }
        for absent in ['`', 'd', 'z', '😂'] {
            assert_eq!(lookup(Data(&large), u32::from(absent)), None);
            assert_eq!(lookup(Data(&small), u32::from(absent)), None);
        }
    }

    #[test]
    fn a_map_with_too_many_segments_does_not_fit() {
        let glyphs = (0..9000_u16).filter_map(|place| Some((char::from_u32(0x4E00 + 2 * u32::from(place))?, place)));
        assert_eq!(basic(&runs(&glyphs.collect())), None);
    }
}
