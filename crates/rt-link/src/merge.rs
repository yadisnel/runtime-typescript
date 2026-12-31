//! Sections whose parts, strings or constants, are written once however many objects have them.

use std::ffi::CStr;

use rt_fast_hash::Map;
use rt_object::elf::{SHF_STRINGS, SectionFlags};

use crate::input::Section;

/// The parts of several sections of the same kind.
#[derive(Debug, Default)]
pub(crate) struct Merged<'data> {
    pub(crate) data: Vec<u8>,
    offsets: Map<&'data [u8], u64>,
}

/// Where the parts of a section went: for each one, its offset in the section and in the output, in order.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pieces(Vec<(u64, u64)>);

impl Pieces {
    /// The offset in the output of an offset in the section.
    pub(crate) fn map(&self, offset: u64) -> u64 {
        let next = self.0.partition_point(|&(input, _)| input <= offset);
        next.checked_sub(1).map_or(0, |piece| {
            let (input, output) = self.0[piece];
            output + (offset - input)
        })
    }
}

impl<'data> Merged<'data> {
    pub(crate) fn add(&mut self, section: &Section<'data>) -> Pieces {
        let mut pieces = Vec::new();
        let mut rest = section.data;
        while !rest.is_empty() {
            let (piece, tail) =
                rest.split_at(piece_len(rest, section.flags, section.entsize as usize));
            let align = section.align as usize;
            let output = *self.offsets.entry(piece).or_insert_with(|| {
                self.data.resize(self.data.len().next_multiple_of(align), 0);
                let offset = self.data.len() as u64;
                self.data.extend_from_slice(piece);
                offset
            });
            pieces.push(((section.data.len() - rest.len()) as u64, output));
            rest = tail;
        }
        Pieces(pieces)
    }
}

/// The length of the first part: a constant, or a string with the zero that ends it.
fn piece_len(data: &[u8], flags: SectionFlags, entsize: usize) -> usize {
    if !flags.contains(SHF_STRINGS) {
        return entsize;
    }
    let end = if entsize == 1 {
        CStr::from_bytes_until_nul(data).ok().map(CStr::count_bytes)
    } else {
        data.chunks(entsize)
            .position(|unit| unit.iter().all(|&byte| byte == 0))
    };
    end.map_or(data.len(), |end| (end + 1) * entsize)
}

#[cfg(test)]
mod tests {
    use rt_object::elf::{SHF_MERGE, SHT_PROGBITS};
    use rt_object::read::Table;

    use super::*;

    fn section(data: &[u8], flags: SectionFlags, entsize: u64, align: u64) -> Section<'_> {
        Section {
            name: b".rodata",
            sh_type: SHT_PROGBITS,
            flags: flags | SHF_MERGE,
            align,
            entsize,
            size: data.len() as u64,
            data,
            relas: Table::default(),
            discarded: false,
            live: true,
        }
    }

    #[test]
    fn strings_once() {
        let mut merged = Merged::default();
        let first = merged.add(&section(b"one\0two\0one\0", SHF_STRINGS, 1, 1));
        let second = merged.add(&section(b"two\0end", SHF_STRINGS, 1, 1));
        assert_eq!(merged.data, b"one\0two\0end");
        assert_eq!([0, 5, 9].map(|offset| first.map(offset)), [0, 5, 1]);
        assert_eq!([1, 4].map(|offset| second.map(offset)), [5, 8]);
        assert_eq!(Pieces::default().map(3), 0);
    }

    #[test]
    fn wide_strings_and_constants() {
        let mut merged = Merged::default();
        let wide = merged.add(&section(b"a\0\0\0b\0\0\0", SHF_STRINGS, 2, 4));
        assert_eq!(merged.data, b"a\0\0\0b\0\0\0");
        assert_eq!(wide.map(4), 4);

        let mut merged = Merged::default();
        let pieces = merged.add(&section(b"\x01\x02\x01\x02\x03\x04", SectionFlags(0), 2, 2));
        assert_eq!(merged.data, [1, 2, 3, 4]);
        assert_eq!([0, 2, 4].map(|offset| pieces.map(offset)), [0, 0, 2]);
    }
}
