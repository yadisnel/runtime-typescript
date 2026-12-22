//! Reads the sections, the symbols and the relocations of an ELF64 little-endian relocatable file.

const FILE_SECTIONS: usize = 40;
const FILE_SECTION_COUNT: usize = 60;
const FILE_SECTION_NAMES: usize = 62;
const SECTION_HEADER: usize = 64;
const SYMBOL: usize = 24;
const RELA: usize = 24;

/// A relocation: where it applies, its type, the name of its symbol and its addend.
#[derive(Debug, PartialEq, Eq)]
pub struct Rela {
    pub offset: usize,
    pub kind: u32,
    pub symbol: String,
    pub addend: i64,
}

pub struct File(pub Vec<u8>);

impl File {
    fn number(&self, offset: usize, size: usize) -> u64 {
        let bytes = self.0[offset..offset + size].iter().rev();
        bytes.fold(0, |value, byte| value << 8 | u64::from(*byte))
    }

    fn index(&self, offset: usize, size: usize) -> usize {
        usize::try_from(self.number(offset, size)).expect("an offset of the file")
    }

    fn text(&self, offset: usize) -> String {
        let bytes = self.0[offset..].iter().take_while(|byte| **byte != 0);
        bytes.map(|byte| char::from(*byte)).collect()
    }

    fn header(&self, section: usize) -> usize {
        self.index(FILE_SECTIONS, 8) + section * SECTION_HEADER
    }

    fn range(&self, section: usize) -> std::ops::Range<usize> {
        let start = self.index(self.header(section) + 24, 8);
        start..start + self.index(self.header(section) + 32, 8)
    }

    fn section(&self, name: &str) -> Option<usize> {
        let names = self.range(self.index(FILE_SECTION_NAMES, 2)).start;
        (0..self.index(FILE_SECTION_COUNT, 2))
            .find(|i| self.text(names + self.index(self.header(*i), 4)) == name)
    }

    /// The contents of a section.
    pub fn data(&self, name: &str) -> Option<&[u8]> {
        self.section(name)
            .map(|section| &self.0[self.range(section)])
    }

    /// The name of a symbol of the table.
    fn symbol(&self, index: usize) -> String {
        let table = self
            .range(self.section(".symtab").expect("a symbol table"))
            .start;
        let names = self
            .range(self.section(".strtab").expect("the names of the symbols"))
            .start;
        self.text(names + self.index(table + index * SYMBOL, 4))
    }

    /// The relocations of a section.
    pub fn relocations(&self, section: &str) -> Vec<Rela> {
        let Some(table) = self.section(&format!(".rela{section}")) else {
            return Vec::new();
        };
        let entries = self.range(table).step_by(RELA);
        let read = |at: usize| Rela {
            offset: self.index(at, 8),
            kind: u32::try_from(self.number(at + 8, 4)).expect("four bytes"),
            symbol: self.symbol(self.index(at + 12, 4)),
            addend: self.number(at + 16, 8).cast_signed(),
        };
        entries.map(read).collect()
    }
}

/// The numbers of common information entries and of frame description entries of `.eh_frame`.
pub fn count_entries(data: &[u8]) -> (usize, usize) {
    let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().expect("four bytes"));
    let (mut at, mut common, mut functions) = (0, 0, 0);
    while at < data.len() && word(at) != 0 {
        if word(at + 4) == 0 {
            common += 1;
        } else {
            functions += 1;
        }
        at += 4 + usize::try_from(word(at)).expect("a length");
    }
    (common, functions)
}
