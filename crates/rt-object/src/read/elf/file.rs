use crate::LittleEndian as LE;
use crate::elf;
use crate::read::util::range;
use crate::read::{Bytes, Error, ReadError, Result, SectionIndex, StringTable, Table};

use super::{FileHeader, ProgramHeader, SectionHeader, SectionTable};

/// A partially parsed ELF file.
#[derive(Debug, Clone, Copy)]
pub struct ElfFile<'data> {
    data: &'data [u8],
    header: FileHeader,
    segments: Table<'data, ProgramHeader>,
    sections: SectionTable<'data>,
}

impl<'data> ElfFile<'data> {
    /// Parse the headers of the file.
    pub fn parse(data: &'data [u8]) -> Result<Self> {
        let header = FileHeader::parse(data)?;
        Ok(ElfFile {
            data,
            header,
            segments: header.program_headers(data)?,
            sections: header.sections(data)?,
        })
    }

    /// The bytes of the file.
    pub fn data(&self) -> &'data [u8] {
        self.data
    }

    /// The file header.
    pub fn header(&self) -> &FileHeader {
        &self.header
    }

    /// The program headers.
    pub fn segments(&self) -> Table<'data, ProgramHeader> {
        self.segments
    }

    /// The section headers and their names.
    pub fn sections(&self) -> &SectionTable<'data> {
        &self.sections
    }
}

impl FileHeader {
    /// Read the file header.
    ///
    /// Also checks that the ident field in the file header is a supported format.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let header: Self = Bytes(data)
            .read_at(0)
            .read_error("Invalid ELF header size or alignment")?;
        let ident = header.e_ident;
        let supported = ident.magic == elf::ELFMAG
            && ident.class == elf::ELFCLASS64
            && ident.data == elf::ELFDATA2LSB
            && ident.version == elf::EV_CURRENT;
        if !supported {
            return Err(Error("Unsupported ELF header"));
        }
        Ok(header)
    }

    /// Return the first section header, if present.
    ///
    /// Section 0 is a special case because getting the section headers normally requires `shnum`, but `shnum` may be in the
    /// first section header.
    fn section_0(&self, data: &[u8]) -> Result<Option<SectionHeader>> {
        let shoff = self.e_shoff.get(LE);
        if shoff == 0 {
            // No section headers is ok.
            return Ok(None);
        }
        if usize::from(self.e_shentsize.get(LE)) != size_of::<SectionHeader>() {
            // Section header size must match.
            return Err(Error("Invalid ELF section header entry size"));
        }
        usize::try_from(shoff)
            .ok()
            .and_then(|offset| Bytes(data).read_at(offset))
            .map(Some)
            .read_error("Invalid ELF section header offset or size")
    }

    /// Return the `e_phnum` field of the header. Handles extended values.
    fn phnum(&self, data: &[u8]) -> Result<u32> {
        let e_phnum = self.e_phnum.get(LE);
        if e_phnum < elf::PN_XNUM {
            return Ok(e_phnum.into());
        }
        // Section 0 must exist if e_phnum overflows.
        self.section_0(data)?
            .map(|section_0| section_0.sh_info.get(LE))
            .read_error("Missing ELF section headers for e_phnum overflow")
    }

    /// Return the slice of program headers.
    pub fn program_headers<'data>(&self, data: &'data [u8]) -> Result<Table<'data, ProgramHeader>> {
        let phoff = self.e_phoff.get(LE);
        if phoff == 0 {
            // No program headers is ok.
            return Ok(Table::default());
        }
        let phnum = self.phnum(data)?;
        if phnum == 0 {
            // No program headers is ok.
            return Ok(Table::default());
        }
        if usize::from(self.e_phentsize.get(LE)) != size_of::<ProgramHeader>() {
            // Program header size must match.
            return Err(Error("Invalid ELF program header entry size"));
        }
        range(
            data,
            phoff,
            u64::from(phnum) * size_of::<ProgramHeader>() as u64,
        )
        .map(Table::new)
        .read_error("Invalid ELF program header size or alignment")
    }

    /// Return the slice of section headers.
    fn section_headers<'data>(
        &self,
        data: &'data [u8],
        section_0: SectionHeader,
    ) -> Result<Table<'data, SectionHeader>> {
        let shnum = match self.e_shnum.get(LE) {
            0 => section_0.sh_size.get(LE),
            shnum => shnum.into(),
        };
        shnum
            .checked_mul(size_of::<SectionHeader>() as u64)
            .and_then(|size| range(data, self.e_shoff.get(LE), size))
            .map(Table::new)
            .read_error("Invalid ELF section header offset/size/alignment")
    }

    /// Return the section index of the names of the sections. Handles extended values.
    fn shstrndx(&self, section_0: SectionHeader) -> Result<SectionIndex> {
        let e_shstrndx = self.e_shstrndx.get(LE);
        if let Some(index) = e_shstrndx.index() {
            return Ok(SectionIndex(index.into()));
        }
        if e_shstrndx == elf::SHN_XINDEX {
            return Ok(section_0.link());
        }
        Err(Error("Invalid ELF e_shstrndx"))
    }

    /// Return the section table.
    pub fn sections<'data>(&self, data: &'data [u8]) -> Result<SectionTable<'data>> {
        let Some(section_0) = self.section_0(data)? else {
            return Ok(SectionTable::default());
        };
        let sections = self.section_headers(data, section_0)?;
        if sections.is_empty() {
            return Ok(SectionTable::default());
        }
        let strings = sections
            .get(self.shstrndx(section_0)?.0)
            .read_error("Invalid ELF e_shstrndx")?
            .data(data)?;
        Ok(SectionTable::new(sections, StringTable::new(strings)))
    }
}
