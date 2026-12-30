//! The parts of the ELF64 objects of LLVM that rt reads back: their functions, and the sections that say which code comes
//! from which place, with their relocations applied (052 FR-006).

use std::collections::HashMap;

const FILE_SECTIONS: usize = 40;
const FILE_SECTION_COUNT: usize = 60;
const FILE_SECTION_NAMES: usize = 62;
const SECTION_HEADER: usize = 64;
const SYMBOL: usize = 24;
const RELA: usize = 24;
const TYPE_SYMTAB: u64 = 2;
const TYPE_RELA: u64 = 4;
/// `STT_FUNC`.
const FUNCTION: u8 = 2;
/// How the sections of the places start, those of their relocations included.
const DEBUG: [&str; 2] = [".debug_", ".rela.debug_"];

/// A place of an object: a section and an offset in it. Section 0 is none: a plain number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Place {
    pub section: usize,
    pub offset: u64,
}

/// A symbol that the object defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Symbol {
    pub name: String,
    pub is_function: bool,
    pub place: Place,
    pub size: u64,
}

/// The number of `size` bytes at `at`, the lowest first; 0 past the end.
pub(crate) fn number(bytes: &[u8], at: usize, size: usize) -> u64 {
    let bytes = at.checked_add(size).and_then(|end| bytes.get(at..end)).unwrap_or_default();
    bytes.iter().rev().fold(0, |value, byte| value << 8 | u64::from(*byte))
}

fn index(bytes: &[u8], at: usize, size: usize) -> usize {
    usize::try_from(number(bytes, at, size)).unwrap_or(usize::MAX)
}

fn text(bytes: &[u8], at: usize) -> String {
    let rest = bytes.get(at..).unwrap_or_default();
    let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    String::from_utf8_lossy(&rest[..end]).into_owned()
}

struct Header {
    /// Where the header is in the file.
    at: usize,
    name: String,
    kind: u64,
    range: std::ops::Range<usize>,
    link: usize,
    info: usize,
}

/// An object.
pub(crate) struct Object<'o> {
    bytes: &'o [u8],
    sections: Vec<Header>,
    /// The section and the value of every symbol, by its number.
    symbols: Vec<Place>,
    pub defined: Vec<Symbol>,
}

/// A section with the places that its relocations name.
#[derive(Debug, Default)]
pub(crate) struct Section<'o> {
    pub bytes: &'o [u8],
    places: HashMap<usize, Place>,
}

impl Section<'_> {
    /// The number or the address of `size` bytes at `at`.
    pub fn place(&self, at: usize, size: usize) -> Place {
        let plain = || Place { section: 0, offset: number(self.bytes, at, size) };
        self.places.get(&at).copied().unwrap_or_else(plain)
    }
}

fn headers(bytes: &[u8]) -> Vec<Header> {
    let start = index(bytes, FILE_SECTIONS, 8);
    let count = index(bytes, FILE_SECTION_COUNT, 2);
    // A file with more sections than 16 bits hold has the number in the first header, and the one of the names after it.
    let count = if count == 0 { index(bytes, start + 32, 8) } else { count };
    let names = match index(bytes, FILE_SECTION_NAMES, 2) {
        0xFFFF => index(bytes, start + 40, 4),
        names => names,
    };
    let names = index(bytes, start + names * SECTION_HEADER + 24, 8);
    let read = |section: usize| {
        let at = start + section * SECTION_HEADER;
        let from = index(bytes, at + 24, 8);
        Header {
            at,
            name: text(bytes, names + index(bytes, at, 4)),
            kind: number(bytes, at + 4, 4),
            range: from..from.saturating_add(index(bytes, at + 32, 8)),
            link: index(bytes, at + 40, 4),
            info: index(bytes, at + 44, 4),
        }
    };
    (0..count).map(read).collect()
}

impl<'o> Object<'o> {
    pub fn read(bytes: &'o [u8]) -> Self {
        let sections = headers(bytes);
        let mut out = Self { bytes, sections, symbols: Vec::new(), defined: Vec::new() };
        let Some(table) = out.sections.iter().find(|section| section.kind == TYPE_SYMTAB) else { return out };
        let names = out.sections.get(table.link).map_or(0, |names| names.range.start);
        // The numbers of the sections that do not fit in 16 bits are in a table of their own.
        let wide = out.sections.iter().find(|section| section.kind == 18).map(|section| section.range.start);
        for (id, at) in table.range.clone().step_by(SYMBOL).enumerate() {
            let section = match (index(bytes, at + 6, 2), wide) {
                (0xFFFF, Some(wide)) => index(bytes, wide + id * 4, 4),
                (section, _) => section,
            };
            let place = Place { section, offset: number(bytes, at + 8, 8) };
            out.symbols.push(place);
            let name = text(bytes, names + index(bytes, at, 4));
            if section != 0 && section < out.sections.len() && !name.is_empty() {
                let is_function = bytes.get(at + 4).is_some_and(|info| info & 0xF == FUNCTION);
                out.defined.push(Symbol { name, is_function, place, size: number(bytes, at + 16, 8) });
            }
        }
        out
    }

    /// The section `name`, empty when the object has none.
    pub fn section(&self, name: &str) -> Section<'o> {
        let Some(found) = self.sections.iter().position(|section| section.name == name) else {
            return Section::default();
        };
        let bytes = self.bytes.get(self.sections[found].range.clone()).unwrap_or_default();
        let tables = self.sections.iter().filter(|table| table.kind == TYPE_RELA && table.info == found);
        let entries = tables.flat_map(|table| table.range.clone().step_by(RELA));
        let places = entries.map(|at| {
            let symbol = self.symbols.get(index(self.bytes, at + 12, 4)).copied().unwrap_or_default();
            let offset = symbol.offset.wrapping_add(number(self.bytes, at + 16, 8));
            (index(self.bytes, at, 8), Place { offset, ..symbol })
        });
        Section { bytes, places: places.collect() }
    }

    /// A copy of the object in which the sections of the places have nothing: the lines they have are numbers that only
    /// rt understands.
    pub fn without_places(&self) -> Vec<u8> {
        let mut out = self.bytes.to_vec();
        for section in &self.sections {
            if DEBUG.iter().any(|start| section.name.starts_with(start)) {
                // The type, the flags and the size: a header of no section.
                for range in [4..16, 32..40] {
                    out[section.at + range.start..section.at + range.end].fill(0);
                }
            }
        }
        out
    }
}
