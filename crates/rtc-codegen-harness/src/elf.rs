//! The parts of an ELF64 little-endian relocatable file that loading it takes.

const FILE_MACHINE: usize = 18;
const FILE_SECTIONS: usize = 40;
const FILE_SECTION_COUNT: usize = 60;
const FILE_SECTION_NAMES: usize = 62;
const SECTION_HEADER: usize = 64;
const SYMBOL: usize = 24;
const RELA: usize = 24;
const TYPE_SYMTAB: u32 = 2;
const TYPE_RELA: u32 = 4;
/// `SHT_NOBITS`: a section of zeros.
const TYPE_NOBITS: u32 = 8;
const FLAG_ALLOC: u64 = 2;
const FLAG_TLS: u64 = 0x400;

/// A section that takes memory.
#[derive(Debug)]
pub struct Section {
    /// Its number in the file.
    pub index: usize,
    /// Its name.
    pub name: String,
    /// Its contents.
    pub data: Vec<u8>,
    /// Its alignment.
    pub align: usize,
    /// Whether each thread has its own copy.
    pub tls: bool,
    /// What has to change in its contents.
    pub relocations: Vec<Relocation>,
}

/// A symbol.
#[derive(Clone, Debug)]
pub struct Symbol {
    /// Its name.
    pub name: String,
    /// The section that defines it, 0 when another file does.
    pub section: usize,
    /// Its offset in the section.
    pub value: u64,
    /// Whether only its file sees it.
    pub local: bool,
    /// Whether several files may define it, all the same.
    pub weak: bool,
}

/// A relocation of a section.
#[derive(Debug)]
pub struct Relocation {
    /// The place that changes, from the start of the section.
    pub offset: usize,
    /// Its type, one of those of the architecture.
    pub kind: u32,
    /// The symbol, by its place in the table.
    pub symbol: usize,
    /// What it adds to the address of the symbol.
    pub addend: i64,
}

/// A file.
#[derive(Debug, Default)]
pub struct Object {
    /// The architecture, `e_machine`.
    pub machine: u16,
    /// The sections that take memory.
    pub sections: Vec<Section>,
    /// The table of symbols.
    pub symbols: Vec<Symbol>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn number(&self, at: usize, size: usize) -> u64 {
        self.0[at..at + size].iter().rev().fold(0, |value, byte| value << 8 | u64::from(*byte))
    }

    fn index(&self, at: usize, size: usize) -> usize {
        usize::try_from(self.number(at, size)).expect("an offset of the file")
    }

    fn word(&self, at: usize) -> u32 {
        u32::try_from(self.number(at, 4)).expect("four bytes")
    }

    fn text(&self, at: usize) -> String {
        let bytes = self.0[at..].iter().take_while(|byte| **byte != 0).copied().collect();
        String::from_utf8(bytes).expect("a name in UTF-8")
    }

    /// The offset of the header of a section.
    fn header(&self, section: usize) -> usize {
        self.index(FILE_SECTIONS, 8) + section * SECTION_HEADER
    }

    fn range(&self, section: usize) -> std::ops::Range<usize> {
        let start = self.index(self.header(section) + 24, 8);
        start..start + self.index(self.header(section) + 32, 8)
    }

    fn section(&self, index: usize) -> Option<Section> {
        let header = self.header(index);
        let flags = self.number(header + 8, 8);
        if flags & FLAG_ALLOC == 0 {
            return None;
        }
        let names = self.range(self.index(FILE_SECTION_NAMES, 2)).start;
        let name = self.text(names + self.index(header, 4));
        let range = self.range(index);
        let zeros = self.word(header + 4) == TYPE_NOBITS;
        let mut data = if zeros { vec![0; range.len()] } else { self.0[range].to_vec() };
        if name == ".eh_frame" {
            // The unwinder reads up to a zero, which the linker of an executable adds.
            data.extend([0; 4]);
        }
        let align = self.index(header + 48, 8).max(1);
        Some(Section { index, name, data, align, tls: flags & FLAG_TLS != 0, relocations: Vec::new() })
    }

    fn symbols(&self, table: usize) -> Vec<Symbol> {
        let names = self.range(self.index(self.header(table) + 40, 4)).start;
        let read = |at: usize| Symbol {
            name: self.text(names + self.index(at, 4)),
            local: self.0[at + 4] >> 4 == 0,
            weak: self.0[at + 4] >> 4 == 2,
            section: self.index(at + 6, 2),
            value: self.number(at + 8, 8),
        };
        self.range(table).step_by(SYMBOL).map(read).collect()
    }

    fn relocations(&self, table: usize) -> Vec<Relocation> {
        let read = |at: usize| Relocation {
            offset: self.index(at, 8),
            kind: self.word(at + 8),
            symbol: self.index(at + 12, 4),
            addend: self.number(at + 16, 8).cast_signed(),
        };
        self.range(table).step_by(RELA).map(read).collect()
    }
}

impl Object {
    /// Reads a file that our own writer made.
    ///
    /// # Panics
    ///
    /// When it is not an ELF64 file.
    pub fn read(bytes: &[u8]) -> Self {
        assert!(bytes.starts_with(b"\x7FELF\x02\x01"), "the object is not a little-endian ELF64 file");
        let file = Reader(bytes);
        let count = file.index(FILE_SECTION_COUNT, 2);
        let mut out = Self {
            machine: u16::try_from(file.number(FILE_MACHINE, 2)).expect("two bytes"),
            sections: (0..count).filter_map(|index| file.section(index)).collect(),
            symbols: Vec::new(),
        };
        for table in 0..count {
            match file.word(file.header(table) + 4) {
                TYPE_SYMTAB => out.symbols = file.symbols(table),
                TYPE_RELA => {
                    let target = file.index(file.header(table) + 44, 4);
                    if let Some(section) = out.sections.iter_mut().find(|section| section.index == target) {
                        section.relocations = file.relocations(table);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The section of the symbol `name`, when this file defines it.
    #[must_use]
    pub fn section_of(&self, name: &str) -> Option<&Section> {
        let symbol = self.symbols.iter().find(|symbol| symbol.name == name && symbol.section != 0)?;
        self.sections.iter().find(|section| section.index == symbol.section)
    }
}
