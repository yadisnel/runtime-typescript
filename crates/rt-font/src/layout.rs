//! The tables `GSUB` and `GPOS` without what they say of the glyphs that are not kept.
//!
//! Every part stays in its place, as in `cff.rs`: what no kept glyph uses turns into zeros. Two parts of a table may be
//! the same bytes, so what is used is written again after the rest is erased, and it is read once more at the end.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::closure::coverage;
use crate::data::{Data, Work, set16};

/// The lookups that only point to others.
const EXTENDED_SUBSTITUTION: u16 = 7;
const EXTENDED_POSITION: u16 = 9;
/// The numbers of a value, and the ones among them that lead to how it varies.
const VARIATIONS: u16 = 0xF0;
/// The format of a table that says where the variation of a number is.
const VARIATION: u16 = 0x8000;
const VARIATION_LENGTH: usize = 6;

/// The variations of a font that are used: a group of them and a row in it.
pub(crate) type Rows = BTreeSet<(u16, u16)>;

struct Cut<'a> {
    table: Data<'a>,
    kept: &'a BTreeSet<u16>,
    erased: Vec<Range<usize>>,
    used: Vec<Range<usize>>,
    /// The lists of pairs whose first glyph is kept, with how many bytes a pair has.
    pairs: BTreeMap<usize, usize>,
    rows: Rows,
    work: Work,
}

/// The bytes of a value with a format.
const fn size_of(format: u16) -> usize {
    2 * format.count_ones() as usize
}

/// The classes of the glyphs, by a table that leaves out the class 0.
fn classes(table: Data<'_>) -> Option<BTreeMap<u16, u16>> {
    let mut classes = BTreeMap::new();
    if table.u16(0)? == 1 {
        let first = table.u16(2)?;
        for (place, class) in table.list(6, table.index(4)?)?.into_iter().enumerate() {
            classes.insert(first.checked_add(u16::try_from(place).ok()?)?, class);
        }
        return Some(classes);
    }
    for place in 0..table.index(2)? {
        let at = 4 + 6 * place;
        let class = table.u16(at + 4)?;
        // The ranges do not meet, so a broken table does not give the same glyphs again and again.
        if classes.last_key_value().is_some_and(|(last, _)| table.u16(at).is_none_or(|first| first <= *last)) {
            return None;
        }
        classes.extend((table.u16(at)?..=table.u16(at + 2)?).map(|glyph| (glyph, class)));
    }
    Some(classes)
}

impl Cut<'_> {
    fn is_kept(&self, glyph: u16) -> bool {
        self.kept.contains(&glyph)
    }

    /// Marks bytes as used or as left over.
    fn mark(&mut self, range: Range<usize>, is_used: bool) -> Option<()> {
        self.work.take(range.len())?;
        if is_used {
            self.used.push(range);
        } else {
            self.erased.push(range);
        }
        Some(())
    }

    /// The variation at an offset from `parent`, which is written at `at`.
    fn variation(&mut self, parent: usize, at: usize, is_used: bool) -> Option<()> {
        let offset = self.table.index(at)?;
        let from = parent + offset;
        if offset == 0 || self.table.u16(from + 4)? != VARIATION {
            return Some(());
        }
        self.mark(from..from + VARIATION_LENGTH, is_used)?;
        if is_used {
            self.rows.insert((self.table.u16(from)?, self.table.u16(from + 2)?));
        }
        Some(())
    }

    /// The variations of the value at `at`, which its bytes lead to.
    fn value(&mut self, parent: usize, at: usize, format: u16, is_used: bool) -> Option<()> {
        for bit in 4..8 {
            if format & VARIATIONS & 1 << bit != 0 {
                self.variation(parent, at + size_of(format & ((1 << bit) - 1)), is_used)?;
            }
        }
        Some(())
    }

    /// The place where a mark joins, at an offset from `parent` that is written at `at`.
    fn anchor(&mut self, parent: usize, at: usize, is_used: bool) -> Option<()> {
        let offset = self.table.index(at)?;
        if offset == 0 {
            return Some(());
        }
        let from = parent + offset;
        let length = match self.table.u16(from)? {
            1 => 6,
            2 => 8,
            _ => 10,
        };
        if length == 10 {
            self.variation(from, from + 6, is_used)?;
            self.variation(from, from + 8, is_used)?;
        }
        // The format stays, so an anchor that nobody uses is still one.
        self.mark(from + 2..from + length, is_used)
    }

    fn lookups(&mut self, extended: u16, cut: fn(&mut Self, u16, usize) -> Option<()>) -> Option<()> {
        let table = self.table;
        let list = table.index(8)?;
        if list == 0 {
            return Some(());
        }
        for place in 0..table.index(list)? {
            let lookup = list + table.index(list + 2 + 2 * place)?;
            let kind = table.u16(lookup)?;
            self.work.take(0)?;
            for place in 0..table.index(lookup + 4)? {
                let part = lookup + table.index(lookup + 6 + 2 * place)?;
                self.work.take(0)?;
                if kind == extended {
                    cut(self, table.u16(part + 2)?, part + table.long(part + 4)?)?;
                } else {
                    cut(self, kind, part)?;
                }
            }
        }
        Some(())
    }

    fn covered(&mut self, part: usize, at: usize) -> Option<Vec<u16>> {
        let glyphs = coverage(self.table.from(part + self.table.index(part + at)?)?)?;
        self.work.take(2 * glyphs.len())?;
        Some(glyphs)
    }

    fn substitution(&mut self, kind: u16, part: usize) -> Option<()> {
        let table = self.table;
        if !matches!((kind, table.u16(part)?), (1, 2) | (2..=4, _)) {
            return Some(());
        }
        let covered = self.covered(part, 2)?;
        for (glyph, place) in covered.into_iter().zip(0..table.index(part + 4)?) {
            let (at, is_kept) = (part + 6 + 2 * place, self.is_kept(glyph));
            match kind {
                1 => self.mark(at..at + 2, is_kept)?,
                4 => self.ligatures(part + table.index(at)?, is_kept)?,
                _ => {
                    let sequence = part + table.index(at)?;
                    self.mark(sequence..sequence + 2 + 2 * table.index(sequence)?, is_kept)?;
                }
            }
        }
        Some(())
    }

    fn ligatures(&mut self, set: usize, is_used: bool) -> Option<()> {
        let count = self.table.index(set)?;
        self.mark(set..set + 2 + 2 * count, is_used)?;
        for place in 0..count {
            let ligature = set + self.table.index(set + 2 + 2 * place)?;
            let length = 2 + 2 * self.table.index(ligature + 2)?;
            self.mark(ligature..ligature + length, is_used)?;
        }
        Some(())
    }

    fn position(&mut self, kind: u16, part: usize) -> Option<()> {
        match (kind, self.table.u16(part)?) {
            (1, 2) => self.singles(part),
            (2, 1) => self.pair_sets(part),
            (2, 2) => self.pair_classes(part),
            (3, _) => self.cursive(part),
            (4 | 6, _) => self.marks(part, false),
            (5, _) => self.marks(part, true),
            _ => Some(()),
        }
    }

    fn singles(&mut self, part: usize) -> Option<()> {
        let format = self.table.u16(part + 4)?;
        let covered = self.covered(part, 2)?;
        for (glyph, place) in covered.into_iter().zip(0..self.table.index(part + 6)?) {
            let at = part + 8 + size_of(format) * place;
            let is_kept = self.is_kept(glyph);
            self.mark(at..at + size_of(format), is_kept)?;
            self.value(part, at, format, is_kept)?;
        }
        Some(())
    }

    fn pair_sets(&mut self, part: usize) -> Option<()> {
        let table = self.table;
        let formats = [table.u16(part + 4)?, table.u16(part + 6)?];
        let size = 2 + size_of(formats[0]) + size_of(formats[1]);
        let covered = self.covered(part, 2)?;
        for (first, place) in covered.into_iter().zip(0..table.index(part + 8)?) {
            let set = part + table.index(part + 10 + 2 * place)?;
            let count = table.index(set)?;
            let is_kept = self.is_kept(first);
            if is_kept {
                self.pairs.insert(set, size);
            }
            self.mark(set..set + 2 + size * count, false)?;
            for pair in 0..count {
                let at = set + 2 + size * pair;
                let is_used = is_kept && self.is_kept(table.u16(at)?);
                self.value(set, at + 2, formats[0], is_used)?;
                self.value(set, at + 2 + size_of(formats[0]), formats[1], is_used)?;
            }
        }
        Some(())
    }

    /// The pairs by classes: a row for each class of the first glyph, with a column for each one of the second.
    fn pair_classes(&mut self, part: usize) -> Option<()> {
        let table = self.table;
        let formats = [table.u16(part + 4)?, table.u16(part + 6)?];
        let of = |at: usize| classes(table.from(part + table.index(part + at)?)?);
        let (first, second) = (of(8)?, of(10)?);
        self.work.take(4 * (first.len() + second.len()) + 2 * self.kept.len())?;
        let class = |classes: &BTreeMap<u16, u16>, glyph: &u16| usize::from(classes.get(glyph).copied().unwrap_or(0));
        let covered = self.covered(part, 2)?;
        let rows: BTreeSet<usize> =
            covered.iter().filter(|glyph| self.is_kept(**glyph)).map(|glyph| class(&first, glyph)).collect();
        let columns: BTreeSet<usize> = self.kept.iter().map(|glyph| class(&second, glyph)).collect();
        let size = size_of(formats[0]) + size_of(formats[1]);
        let mut at = part + 16;
        for row in 0..table.index(part + 12)? {
            for column in 0..table.index(part + 14)? {
                let is_used = rows.contains(&row) && columns.contains(&column);
                self.mark(at..at + size, is_used)?;
                self.value(part, at, formats[0], is_used)?;
                self.value(part, at + size_of(formats[0]), formats[1], is_used)?;
                at += size;
            }
        }
        Some(())
    }

    fn cursive(&mut self, part: usize) -> Option<()> {
        let covered = self.covered(part, 2)?;
        for (glyph, place) in covered.into_iter().zip(0..self.table.index(part + 4)?) {
            let (at, is_kept) = (part + 6 + 4 * place, self.is_kept(glyph));
            self.anchor(part, at, is_kept)?;
            self.anchor(part, at + 2, is_kept)?;
        }
        Some(())
    }

    /// The marks over letters, over other marks and, with `of_ligatures`, over the parts of a ligature.
    fn marks(&mut self, part: usize, of_ligatures: bool) -> Option<()> {
        let table = self.table;
        let (marks, bases) = (self.covered(part, 2)?, self.covered(part, 4)?);
        let count = table.index(part + 6)?;
        let (own, others) = (part + table.index(part + 8)?, part + table.index(part + 10)?);
        for (mark, place) in marks.into_iter().zip(0..table.index(own)?) {
            let is_kept = self.is_kept(mark);
            self.anchor(own, own + 2 + 4 * place + 2, is_kept)?;
        }
        for (base, place) in bases.into_iter().zip(0..table.index(others)?) {
            let is_kept = self.is_kept(base);
            let (parent, first, parts) = if of_ligatures {
                let ligature = others + table.index(others + 2 + 2 * place)?;
                (ligature, ligature + 2, table.index(ligature)?)
            } else {
                (others, others + 2 + 2 * count * place, 1)
            };
            self.work.take(2 * count * parts)?;
            for anchor in 0..count * parts {
                self.anchor(parent, first + 2 * anchor, is_kept)?;
            }
        }
        Some(())
    }

    /// The pairs of a list whose second glyph is kept too.
    fn kept_pairs<'t>(&self, table: Data<'t>, set: usize, size: usize) -> Option<Vec<&'t [u8]>> {
        let records = (0..table.index(set)?).map(|pair| table.bytes(set + 2 + size * pair, size));
        let records: Vec<&[u8]> = records.collect::<Option<_>>()?;
        Some(
            records
                .into_iter()
                .filter(|record| Data(record).u16(0).is_some_and(|second| self.is_kept(second)))
                .collect(),
        )
    }

    /// The table without what is left over; nothing when a part that is used would not be the same.
    fn written(&self) -> Option<Vec<u8>> {
        let mut out = self.table.0.to_vec();
        for range in &self.erased {
            out.get_mut(range.clone())?.fill(0);
        }
        for range in &self.used {
            out.get_mut(range.clone())?.copy_from_slice(self.table.0.get(range.clone())?);
        }
        for (set, size) in &self.pairs {
            let records = self.kept_pairs(self.table, *set, *size)?;
            set16(&mut out, *set, u16::try_from(records.len()).ok()?);
            for (place, record) in records.iter().enumerate() {
                let at = set + 2 + size * place;
                out.get_mut(at..at + size)?.copy_from_slice(record);
            }
        }
        let is_the_same = self.used.iter().all(|range| out.get(range.clone()) == self.table.0.get(range.clone()))
            && self.pairs.iter().all(|(set, size)| {
                self.kept_pairs(Data(&out), *set, *size) == self.kept_pairs(self.table, *set, *size)
            });
        is_the_same.then_some(out)
    }
}

impl<'a> Cut<'a> {
    const fn new(table: Data<'a>, kept: &'a BTreeSet<u16>) -> Self {
        Self {
            table,
            kept,
            erased: Vec::new(),
            used: Vec::new(),
            pairs: BTreeMap::new(),
            rows: Rows::new(),
            work: Work::new(),
        }
    }
}

pub(crate) fn substitutions(table: Data<'_>, kept: &BTreeSet<u16>) -> Option<Vec<u8>> {
    let mut cut = Cut::new(table, kept);
    cut.lookups(EXTENDED_SUBSTITUTION, Cut::substitution)?;
    Some(cut.written().unwrap_or_else(|| table.0.to_vec()))
}

/// `GPOS`, and the rows of the variations of `GDEF` that it uses.
pub(crate) fn positions(table: Data<'_>, kept: &BTreeSet<u16>) -> Option<(Vec<u8>, Rows)> {
    let mut cut = Cut::new(table, kept);
    cut.lookups(EXTENDED_POSITION, Cut::position)?;
    Some((cut.written().unwrap_or_else(|| table.0.to_vec()), cut.rows))
}
