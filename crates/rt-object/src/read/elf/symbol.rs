use crate::LittleEndian as LE;
use crate::elf;
use crate::endian::U32;
use crate::read::{ReadError, Result, SectionIndex, StringTable, SymbolIndex, Table};

use super::{SectionHeader, SectionTable, Sym};

/// A table of symbol entries in an ELF file.
///
/// Also includes the string table used for the symbol names.
#[derive(Debug, Default, Clone, Copy)]
pub struct SymbolTable<'data> {
    symbols: Table<'data, Sym>,
    strings: StringTable<'data>,
    shndx: Table<'data, U32<LE>>,
}

impl<'data> SymbolTable<'data> {
    /// Parse the given symbol table section.
    pub fn parse(
        data: &'data [u8],
        sections: &SectionTable<'data>,
        section_index: SectionIndex,
        section: &SectionHeader,
    ) -> Result<Self> {
        let shndx = sections
            .enumerate()
            .find(|(_, s)| s.sh_type.get(LE) == elf::SHT_SYMTAB_SHNDX && s.link() == section_index);
        Ok(SymbolTable {
            symbols: section.data_as_table(data)?,
            strings: sections.strings(data, section.link())?,
            shndx: match shndx {
                Some((_, shndx)) => shndx.data_as_table(data)?,
                None => Table::default(),
            },
        })
    }

    /// Iterate over the symbols and their indices.
    ///
    /// This includes the null symbol at index 0, which you will usually need to skip.
    pub fn enumerate(&self) -> impl Iterator<Item = (SymbolIndex, Sym)> + use<'data> {
        self.symbols
            .iter()
            .enumerate()
            .map(|(i, sym)| (SymbolIndex(i), sym))
    }

    /// Return true if the symbol table is empty.
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    /// The number of symbols.
    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    /// Get the symbol at the given index.
    ///
    /// Returns an error for null entry at index 0.
    pub fn symbol(&self, index: SymbolIndex) -> Result<Sym> {
        self.symbols
            .get(index.0)
            .filter(|_| index != SymbolIndex(0))
            .read_error("Invalid ELF symbol index")
    }

    /// Return the section index for the given symbol.
    ///
    /// This uses the extended section index if present.
    pub fn symbol_section(&self, symbol: &Sym, index: SymbolIndex) -> Result<Option<SectionIndex>> {
        let shndx = symbol.st_shndx.get(LE);
        if shndx != elf::SHN_XINDEX {
            return Ok(shndx.index().map(|index| SectionIndex(index.into())));
        }
        let shndx = self
            .shndx
            .get(index.0)
            .read_error("Missing ELF symbol extended index")?;
        Ok(Some(SectionIndex(shndx.get(LE) as usize)).filter(|index| index.0 != 0))
    }

    /// Return the symbol name for the given symbol.
    pub fn symbol_name(&self, symbol: &Sym) -> Result<&'data [u8]> {
        self.strings
            .get(symbol.st_name.get(LE))
            .read_error("Invalid ELF symbol name offset")
    }
}
