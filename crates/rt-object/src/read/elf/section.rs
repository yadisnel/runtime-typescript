use crate::LittleEndian as LE;
use crate::elf;
use crate::endian::U32;
use crate::pod::Pod;
use crate::read::util::range;
use crate::read::{Bytes, Error, ReadError, Result, SectionIndex, StringTable, Table};

use super::{
    DynamicTable, Rela, SectionHeader, SymbolTable, VerdefIterator, VerneedIterator, VersionTable,
};

/// The table of section headers in an ELF file.
///
/// Also includes the string table used for the section names.
#[derive(Debug, Default, Clone, Copy)]
pub struct SectionTable<'data> {
    sections: Table<'data, SectionHeader>,
    strings: StringTable<'data>,
}

impl<'data> SectionTable<'data> {
    /// Create a new section table.
    pub fn new(sections: Table<'data, SectionHeader>, strings: StringTable<'data>) -> Self {
        SectionTable { sections, strings }
    }

    /// Iterate over the section headers and their indices.
    ///
    /// This includes the null section at index 0, which you will usually need to skip.
    pub fn enumerate(&self) -> impl Iterator<Item = (SectionIndex, SectionHeader)> + use<'data> {
        self.sections
            .iter()
            .enumerate()
            .map(|(i, section)| (SectionIndex(i), section))
    }

    /// Return true if the section table is empty.
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    /// The number of section headers.
    pub fn len(&self) -> usize {
        self.sections.len()
    }

    /// Get the section header at the given index.
    ///
    /// Returns an error for the null section at index 0.
    pub fn section(&self, index: SectionIndex) -> Result<SectionHeader> {
        self.sections
            .get(index.0)
            .filter(|_| index != SectionIndex(0))
            .read_error("Invalid ELF section index")
    }

    /// Return the section header with the given name.
    ///
    /// Ignores sections with invalid names.
    pub fn section_by_name(&self, name: &[u8]) -> Option<(SectionIndex, SectionHeader)> {
        self.enumerate()
            .find(|(_, section)| self.section_name(section) == Ok(name))
    }

    /// Return the section name for the given section header.
    pub fn section_name(&self, section: &SectionHeader) -> Result<&'data [u8]> {
        self.strings
            .get(section.sh_name.get(LE))
            .read_error("Invalid ELF section name offset")
    }

    /// Return the string table at the given section index.
    ///
    /// Returns an empty string table if the index is 0.
    /// Returns an error if the section is not a string table.
    pub fn strings(&self, data: &'data [u8], index: SectionIndex) -> Result<StringTable<'data>> {
        if index == SectionIndex(0) {
            return Ok(StringTable::default());
        }
        let section = self.section(index)?;
        if section.sh_type.get(LE) != elf::SHT_STRTAB {
            return Err(Error("Invalid ELF string section type"));
        }
        Ok(StringTable::new(section.data(data)?))
    }

    /// The first section of the given type.
    fn section_by_type(&self, sh_type: elf::SectionType) -> Option<(SectionIndex, SectionHeader)> {
        self.enumerate()
            .find(|(_, section)| section.sh_type.get(LE) == sh_type)
    }

    /// Return the symbol table of the given section type.
    ///
    /// Returns an empty symbol table if the symbol table does not exist.
    pub fn symbols(
        &self,
        data: &'data [u8],
        sh_type: elf::SectionType,
    ) -> Result<SymbolTable<'data>> {
        match self.section_by_type(sh_type) {
            Some((index, section)) => SymbolTable::parse(data, self, index, &section),
            None => Ok(SymbolTable::default()),
        }
    }

    /// Return the contents of the first `SHT_DYNAMIC` section.
    ///
    /// Returns an empty dynamic table if there is no `SHT_DYNAMIC` section.
    pub fn dynamic_table(&self, data: &'data [u8]) -> Result<DynamicTable<'data>> {
        match self.section_by_type(elf::SHT_DYNAMIC) {
            Some((_, section)) => DynamicTable::parse(data, self, &section),
            None => Ok(DynamicTable::default()),
        }
    }

    /// Return the versions of the dynamic symbols.
    ///
    /// Returns an empty version table if there is no `SHT_GNU_VERSYM` section.
    pub fn versions(&self, data: &'data [u8]) -> Result<VersionTable<'data>> {
        let Some((_, versym)) = self.section_by_type(elf::SHT_GNU_VERSYM) else {
            return Ok(VersionTable::default());
        };
        let (_, dynsym) = self
            .section_by_type(elf::SHT_DYNSYM)
            .read_error("Missing ELF dynamic symbols for the versions")?;
        let strings = self.strings(data, dynsym.link())?;
        let contents = |sh_type| match self.section_by_type(sh_type) {
            Some((_, section)) => section.data(data),
            None => Ok(&[][..]),
        };
        VersionTable::parse(
            versym.data_as_table(data)?,
            VerdefIterator::new(contents(elf::SHT_GNU_VERDEF)?),
            VerneedIterator::new(contents(elf::SHT_GNU_VERNEED)?),
            strings,
        )
    }
}

impl SectionHeader {
    /// Get the `sh_link` field as a section index.
    ///
    /// This may return a null section index, and does not check for validity.
    pub fn link(&self) -> SectionIndex {
        SectionIndex(self.sh_link.get(LE) as usize)
    }

    /// Get the `sh_info` field as a section index.
    ///
    /// This may return a null section index, and does not check for validity.
    pub fn info_link(&self) -> SectionIndex {
        SectionIndex(self.sh_info.get(LE) as usize)
    }

    /// Return the section data.
    ///
    /// Returns `Ok(&[])` if the section has no data.
    /// Returns `Err` for invalid values.
    pub fn data<'data>(&self, data: &'data [u8]) -> Result<&'data [u8]> {
        if self.sh_type.get(LE) == elf::SHT_NOBITS {
            return Ok(&[]);
        }
        range(data, self.sh_offset.get(LE), self.sh_size.get(LE))
            .read_error("Invalid ELF section size or offset")
    }

    /// Return the section data as a table of the given type.
    ///
    /// Allows padding at the end of the data.
    pub fn data_as_table<'data, T: Pod>(&self, data: &'data [u8]) -> Result<Table<'data, T>> {
        self.data(data).map(Table::new)
    }

    /// Return the `Rela` entries in the section and the linked symbol table index.
    ///
    /// Returns `Ok(None)` if the section does not contain relocations.
    /// Returns `Err` for invalid values.
    pub fn rela<'data>(
        &self,
        data: &'data [u8],
    ) -> Result<Option<(Table<'data, Rela>, SectionIndex)>> {
        if self.sh_type.get(LE) != elf::SHT_RELA {
            return Ok(None);
        }
        Ok(Some((self.data_as_table(data)?, self.link())))
    }

    /// Return the contents of a group section.
    ///
    /// The first value is a `GRP_*` value, and the remaining values
    /// are section indices.
    ///
    /// Returns `Ok(None)` if the section does not define a group.
    /// Returns `Err` for invalid values.
    pub fn group<'data>(
        &self,
        data: &'data [u8],
    ) -> Result<Option<(elf::GroupFlags, Table<'data, U32<LE>>)>> {
        if self.sh_type.get(LE) != elf::SHT_GROUP {
            return Ok(None);
        }
        let mut contents = Bytes(self.data(data)?);
        let flags: U32<LE, elf::GroupFlags> = contents
            .read()
            .read_error("Invalid ELF group section offset or size")?;
        Ok(Some((flags.get(LE), Table::new(contents.0))))
    }
}
