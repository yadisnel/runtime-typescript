//! A font with only what a set of characters needs.

use std::collections::{BTreeMap, BTreeSet};

use crate::closure::{Rule, reached, substitutions};
use crate::cmap::{Characters, always};
use crate::data::{Data, set16};
use crate::glyf::{self, Outlines};
use crate::layout::{self, Rows};
use crate::sfnt::{Font, Tag};
use crate::{FontError, cff, colors, variation};

/// The tables that a browser reads. The rest are of old systems, or a signature that a changed font has lost.
const KEPT: [&[u8; 4]; 38] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm", b"prep", b"gasp",
    b"glyf", b"loca", b"gvar", b"cvar", b"CFF ", b"CFF2", b"VORG", b"vhea", b"vmtx", b"kern", b"BASE", b"GDEF",
    b"GPOS", b"GSUB", b"MATH", b"COLR", b"CPAL", b"SVG ", b"CBDT", b"CBLC", b"sbix", b"fvar", b"avar", b"STAT",
    b"HVAR", b"MVAR",
];
/// The first and the last character in `OS/2`.
const FIRST_CHARACTER: usize = 64;
const LAST_CHARACTER: usize = 66;
/// `post` without the names of the glyphs.
const NAMELESS: [u8; 4] = [0, 3, 0, 0];
const POST_LENGTH: usize = 32;

/// Writes a table with only the glyphs that are kept.
type Cut = fn(Data<'_>, &BTreeSet<u16>) -> Option<Vec<u8>>;

/// Reads `tag` with `read`; nothing when the font has no such table.
fn with<T>(font: &Font, tag: Tag, read: impl FnOnce(Data<'_>) -> Option<T>) -> Result<Option<T>, FontError> {
    font.table(tag).map(|table| read(table).ok_or(FontError::Broken(tag))).transpose()
}

impl Font {
    /// Whether the font has a glyph for `character`.
    #[must_use]
    pub fn has(&self, character: char) -> bool {
        let characters = self.table(*b"cmap").and_then(Characters::of);
        characters.is_some_and(|characters| characters.glyph(character).is_some())
    }

    /// The font with only the glyphs that a text with `characters` may show. Its features, its kerning and its axes are
    /// the same, and each glyph keeps its number.
    ///
    /// # Errors
    ///
    /// The table that is broken.
    pub fn subset(&self, characters: &BTreeSet<char>) -> Result<Self, FontError> {
        let map = Characters::of(self.need(*b"cmap")?).ok_or(FontError::Broken(*b"cmap"))?;
        let found = characters.iter().filter_map(|character| Some((*character, map.glyph(*character)?)));
        let glyphs: BTreeMap<char, u16> = found.collect();
        let mut tables = self.tables.clone();
        tables.retain(|tag, _| KEPT.contains(&tag) || tag == b"VVAR");
        // The formulas take their large signs from their own table, and no rule here reads it.
        if !tables.contains_key(b"MATH") {
            let mut rules = self.rules()?;
            rules.push(always(map.selected(characters).ok_or(FontError::Broken(*b"cmap"))?));
            let kept = reached(glyphs.values().copied(), &rules);
            tables.extend(self.cut(&kept)?);
        }
        tables.insert(*b"cmap", map.table(&glyphs));
        if let Some(post) = tables.get_mut(b"post").filter(|post| post.len() >= POST_LENGTH) {
            post.truncate(POST_LENGTH);
            post[..NAMELESS.len()].copy_from_slice(&NAMELESS);
        }
        if let (Some(system), Some(first), Some(last)) =
            (tables.get_mut(b"OS/2"), glyphs.keys().next(), glyphs.keys().next_back())
        {
            set16(system, FIRST_CHARACTER, u16::try_from(u32::from(*first)).unwrap_or(u16::MAX));
            set16(system, LAST_CHARACTER, u16::try_from(u32::from(*last)).unwrap_or(u16::MAX));
        }
        Ok(Self { flavor: self.flavor, tables })
    }

    fn outlines(&self) -> Result<Option<Outlines<'_>>, FontError> {
        let Some(glyf) = self.table(*b"glyf") else { return Ok(None) };
        let is_long = self.need(*b"head")?.u16(50).ok_or(FontError::Broken(*b"head"))? != 0;
        Ok(Some(Outlines::new(glyf, self.need(*b"loca")?, is_long, self.glyphs()?)))
    }

    fn rules(&self) -> Result<Vec<Rule>, FontError> {
        let mut rules = with(self, *b"GSUB", substitutions)?.unwrap_or_default();
        rules.extend(with(self, *b"COLR", colors::layers)?.unwrap_or_default());
        if let Some(outlines) = self.outlines()? {
            rules.extend(outlines.parts().ok_or(FontError::Broken(*b"glyf"))?);
        }
        Ok(rules)
    }

    /// The tables that have something for each glyph, with only that of `kept`.
    fn cut(&self, kept: &BTreeSet<u16>) -> Result<BTreeMap<Tag, Vec<u8>>, FontError> {
        let mut tables = BTreeMap::new();
        if let Some(outlines) = self.outlines()? {
            let (glyf, loca) = outlines.cut(kept).ok_or(FontError::Broken(*b"glyf"))?;
            tables.extend([(*b"glyf", glyf), (*b"loca", loca)]);
        }
        for (tag, cut) in [
            (*b"gvar", glyf::variations as Cut),
            (*b"CFF ", cff::cut),
            (*b"CFF2", cff::cut),
            (*b"GSUB", layout::substitutions),
            (*b"HVAR", variation::metrics),
            (*b"VVAR", variation::metrics),
        ] {
            if let Some(table) = with(self, tag, |table| cut(table, kept))? {
                tables.insert(tag, table);
            }
        }
        let mut rows = Rows::new();
        if let Some((table, used)) = with(self, *b"GPOS", |table| layout::positions(table, kept))? {
            tables.insert(*b"GPOS", table);
            rows = used;
        }
        if let Some(table) = with(self, *b"GDEF", |table| variation::definitions(table, &rows))? {
            tables.insert(*b"GDEF", table);
        }
        for (metrics, header) in [(b"hmtx", b"hhea"), (b"vmtx", b"vhea")] {
            if self.tables.contains_key(metrics) {
                let count = self.need(*header)?.index(34).ok_or(FontError::Broken(*header))?;
                let table = with(self, *metrics, |table| Some(sizes(table, count, kept)))?;
                tables.extend(table.map(|table| (*metrics, table)));
            }
        }
        Ok(tables)
    }
}

/// The metrics with zeros for the glyphs that are not kept: they pack better. The last of the `count` widths is the one
/// of the glyphs after it, so it stays.
fn sizes(table: Data<'_>, count: usize, kept: &BTreeSet<u16>) -> Vec<u8> {
    let mut out = table.0.to_vec();
    for (glyph, size) in out.chunks_mut(4).take(count.saturating_sub(1)).enumerate() {
        if !u16::try_from(glyph).is_ok_and(|glyph| kept.contains(&glyph)) {
            size.fill(0);
        }
    }
    out
}
