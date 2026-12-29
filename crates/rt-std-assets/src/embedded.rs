//! The section `.rt_assets` (045 `contracts/assets-section.md`): an index in the order of the names, and what it points
//! to. The compiler writes it with the constants of this module, and the program reads it without copies.

use std::cmp::Ordering;

/// What the section begins with: its name and the version of its format.
pub const MAGIC: [u8; 8] = *b"rtassets";
/// The version of the format.
pub const VERSION: u32 = 1;
/// The bytes before the index: the magic, the version and how many assets there are.
pub const HEADER: usize = 16;
/// The bytes of an entry of the index: five ranges, each a place and a length, and the flags.
pub const ENTRY: usize = 44;
/// The flag of an asset whose bytes are in the folder beside the executable: its ranges only have their lengths.
pub const ON_DISK: u32 = 1;
/// The flag of an asset with a gzip variant.
pub const HAS_GZIP: u32 = 2;
/// The flag of an asset with a brotli variant.
pub const HAS_BROTLI: u32 = 4;

/// The bytes of an asset, or how many there are in its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content<'a> {
    /// They are in the executable.
    Held(&'a [u8]),
    /// They are in the folder beside it.
    OnDisk(u32),
}

/// An asset of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asset<'a> {
    /// The name after `/_a/`.
    pub name: &'a str,
    /// The value of its `Content-Type`.
    pub media_type: &'a str,
    /// Its bytes.
    pub plain: Content<'a>,
    /// Its bytes in gzip.
    pub gzip: Option<Content<'a>>,
    /// Its bytes in brotli.
    pub brotli: Option<Content<'a>>,
}

/// The assets of a section.
#[derive(Debug, Clone, Copy)]
pub struct Assets<'a> {
    section: &'a [u8],
    count: usize,
}

impl<'a> Assets<'a> {
    /// The assets of `section`; nothing when it is not one of this version or its index does not fit in it.
    #[must_use]
    pub fn of(section: &'a [u8]) -> Option<Self> {
        let is_known = section.starts_with(&MAGIC) && number(section, MAGIC.len())? == VERSION;
        let count = usize::try_from(number(section, MAGIC.len() + 4)?).ok()?;
        let end = count.checked_mul(ENTRY)?.checked_add(HEADER)?;
        (is_known && end <= section.len()).then_some(Self { section, count })
    }

    /// How many there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The asset at `place` in the order of the names.
    #[must_use]
    pub fn at(&self, place: usize) -> Option<Asset<'a>> {
        let entry = (place < self.count).then_some(HEADER + place * ENTRY)?;
        let flags = number(self.section, entry + ENTRY - 4)?;
        let range = |field: usize| {
            Some((number(self.section, entry + field * 8)?, number(self.section, entry + field * 8 + 4)?))
        };
        let held = |field: usize| {
            let (start, length) = range(field)?;
            let start = usize::try_from(start).ok()?;
            self.section.get(start..start.checked_add(usize::try_from(length).ok()?)?)
        };
        let content = |field: usize| {
            if flags & ON_DISK == 0 { held(field).map(Content::Held) } else { Some(Content::OnDisk(range(field)?.1)) }
        };
        let variant = |flag: u32, field: usize| if flags & flag == 0 { None } else { content(field) };
        Some(Asset {
            name: std::str::from_utf8(held(0)?).ok()?,
            media_type: std::str::from_utf8(held(1)?).ok()?,
            plain: content(2)?,
            gzip: variant(HAS_GZIP, 3),
            brotli: variant(HAS_BROTLI, 4),
        })
    }

    /// The asset with the name `name`.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<Asset<'a>> {
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = low.midpoint(high);
            let asset = self.at(middle)?;
            match asset.name.cmp(name) {
                Ordering::Equal => return Some(asset),
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
            }
        }
        None
    }
}

/// The number of four bytes at `place`.
fn number(section: &[u8], place: usize) -> Option<u32> {
    section.get(place..)?.first_chunk().map(|bytes| u32::from_le_bytes(*bytes))
}
