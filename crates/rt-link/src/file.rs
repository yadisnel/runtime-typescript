//! The file around the contents: its headers and its table of sections.

use rt_object::LittleEndian as LE;
use rt_object::elf::{self, SectionFlags, SectionType, SymbolSection};
use rt_object::endian::{U16, U32, U64};
use rt_object::read::elf::{FileHeader, ProgramHeader, Rela, SectionHeader, Sym};

use crate::dynamic::{Strings, put};
use crate::resolve::Definition;
use crate::write::Writer;
use crate::{Error, Result};

/// A section that is not loaded.
#[derive(Clone, Debug)]
pub(crate) struct Extra<'a> {
    pub(crate) name: &'a [u8],
    pub(crate) sh_type: SectionType,
    pub(crate) flags: SectionFlags,
    pub(crate) align: u64,
    pub(crate) info: u32,
    pub(crate) data: Vec<u8>,
}

impl<'a> Extra<'a> {
    pub(crate) fn new(name: &'a [u8], sh_type: SectionType, align: u64, data: Vec<u8>) -> Self {
        Self {
            name,
            sh_type,
            flags: SectionFlags(0),
            align,
            info: 0,
            data,
        }
    }
}

/// An executable, or the file with its debugging information.
pub(crate) struct File<'data, 'a> {
    writer: Writer<'data, 'a>,
    /// The loaded part. The file with the debugging information does not have it.
    image: Option<Vec<u8>>,
    extras: Vec<Extra<'a>>,
}

impl<'data, 'a> File<'data, 'a> {
    pub(crate) fn new(writer: Writer<'data, 'a>, image: Option<Vec<u8>>) -> Self {
        Self {
            writer,
            image,
            extras: Vec::new(),
        }
    }

    pub(crate) fn add(&mut self, section: Extra<'a>) {
        self.extras.push(section);
    }

    pub(crate) fn finish(self) -> Result<Vec<u8>> {
        let layout = self.writer.layout;
        let has_image = self.image.is_some();
        let headers = size_of::<FileHeader>() + layout.segments.len() * size_of::<ProgramHeader>();
        let mut out = self.image.unwrap_or_else(|| vec![0; headers]);
        let loaded: Vec<_> = layout
            .sections
            .iter()
            .filter(|section| section.is_alloc())
            .collect();
        let mut names: Vec<&[u8]> = vec![b""];
        names.extend(loaded.iter().map(|section| section.name));
        names.extend(self.extras.iter().map(|section| section.name));
        names.push(b".shstrtab");
        if names.len() >= usize::from(elf::SHN_LORESERVE) {
            return Err(Error::new("the executable has too many sections"));
        }
        let mut strings = Strings::default();
        let offsets: Vec<u32> = names.iter().map(|name| strings.add(name)).collect();
        let link = |name: &[u8]| {
            let target = link_of(name);
            names
                .iter()
                .position(|name| target == Some(name))
                .unwrap_or(0) as u32
        };

        let mut table = Vec::new();
        put(&mut table, &header(0, elf::SHT_NULL, SectionFlags(0), 0));
        for (section, &name) in loaded.iter().zip(&offsets[1..]) {
            // The file with the debugging information keeps the notes: the build id says which executable it is of.
            let has_bytes = has_image || section.sh_type == elf::SHT_NOTE;
            let sh_type = if has_bytes {
                section.sh_type
            } else {
                elf::SHT_NOBITS
            };
            let mut offset = if has_image { section.offset } else { 0 };
            if has_bytes && !has_image {
                out.resize(out.len().next_multiple_of(section.align as usize), 0);
                offset = out.len() as u64;
                let mut content = vec![0; section.size as usize];
                self.writer.section(section, &mut content)?;
                out.extend(content);
            }
            put(
                &mut table,
                &SectionHeader {
                    sh_addr: U64::new(LE, section.address),
                    sh_offset: U64::new(LE, offset),
                    sh_size: U64::new(LE, section.size),
                    sh_link: U32::new(LE, link(section.name)),
                    // The number of local symbols of .dynsym: only the first one.
                    sh_info: U32::new(
                        LE,
                        match section.name {
                            b".dynsym" => 1,
                            b".gnu.version_r" => layout.imports.verneed_count,
                            _ => 0,
                        },
                    ),
                    sh_entsize: U64::new(LE, entry_size(section.name)),
                    ..header(name, sh_type, section.flags, section.align)
                },
            );
        }
        let last = Extra::new(b".shstrtab", elf::SHT_STRTAB, 1, strings.0);
        for (section, &name) in self
            .extras
            .iter()
            .chain([&last])
            .zip(&offsets[1 + loaded.len()..])
        {
            out.resize(out.len().next_multiple_of(section.align as usize), 0);
            put(
                &mut table,
                &SectionHeader {
                    sh_offset: U64::new(LE, out.len() as u64),
                    sh_size: U64::new(LE, section.data.len() as u64),
                    sh_link: U32::new(LE, link(section.name)),
                    sh_info: U32::new(LE, section.info),
                    sh_entsize: U64::new(LE, entry_size(section.name)),
                    ..header(name, section.sh_type, section.flags, section.align)
                },
            );
            out.extend_from_slice(&section.data);
        }
        out.resize(out.len().next_multiple_of(8), 0);
        let start = self
            .writer
            .headers(out.len() as u64, names.len(), has_image)?;
        out[..start.len()].copy_from_slice(&start);
        out.extend_from_slice(&table);
        Ok(out)
    }
}

/// A header with the fields that every section has.
fn header(name: u32, sh_type: SectionType, flags: SectionFlags, align: u64) -> SectionHeader {
    SectionHeader {
        sh_name: U32::new(LE, name),
        sh_type: U32::new(LE, sh_type),
        sh_flags: U64::new(LE, flags),
        sh_addr: U64::default(),
        sh_offset: U64::default(),
        sh_size: U64::default(),
        sh_link: U32::default(),
        sh_info: U32::default(),
        sh_addralign: U64::new(LE, align),
        sh_entsize: U64::default(),
    }
}

/// The section that completes another one.
fn link_of(name: &[u8]) -> Option<&'static [u8]> {
    Some(match name {
        b".gnu.hash" | b".gnu.version" | b".rela.dyn" => b".dynsym",
        b".dynsym" | b".gnu.version_r" | b".dynamic" => b".dynstr",
        b".symtab" => b".strtab",
        _ => return None,
    })
}

fn entry_size(name: &[u8]) -> u64 {
    match name {
        b".dynsym" | b".symtab" => size_of::<Sym>() as u64,
        b".rela.dyn" => size_of::<Rela>() as u64,
        b".gnu.version" => 2,
        b".dynamic" => 16,
        _ => 0,
    }
}

impl Writer<'_, '_> {
    /// The file header and the program headers.
    fn headers(&self, sections: u64, count: usize, has_image: bool) -> Result<Vec<u8>> {
        let start = self.program.global(b"_start");
        let entry = start.filter(|start| matches!(start.definition, Definition::Section { .. }));
        let entry = entry
            .and_then(|start| self.layout.address(start.definition, &start.sym, 0, 0))
            .ok_or_else(|| Error::new("_start is not defined"))?;
        let mut out = Vec::new();
        put(
            &mut out,
            &FileHeader {
                e_ident: elf::Ident {
                    magic: elf::ELFMAG,
                    class: elf::ELFCLASS64,
                    data: elf::ELFDATA2LSB,
                    version: elf::EV_CURRENT,
                    os_abi: elf::ELFOSABI_NONE,
                    abi_version: 0,
                    padding: [0; 7],
                },
                e_type: U16::new(LE, elf::ET_DYN),
                e_machine: U16::new(LE, self.program.machine.elf()),
                e_version: U32::new(LE, elf::EV_CURRENT.0.into()),
                e_entry: U64::new(LE, entry),
                e_phoff: U64::new(LE, size_of::<FileHeader>() as u64),
                e_shoff: U64::new(LE, sections),
                e_flags: U32::default(),
                e_ehsize: U16::new(LE, size_of::<FileHeader>() as u16),
                e_phentsize: U16::new(LE, size_of::<ProgramHeader>() as u16),
                e_phnum: U16::new(LE, self.layout.segments.len() as u16),
                e_shentsize: U16::new(LE, size_of::<SectionHeader>() as u16),
                e_shnum: U16::new(LE, count as u16),
                e_shstrndx: U16::new(LE, SymbolSection::new(count as u32 - 1)),
            },
        );
        for segment in &self.layout.segments {
            // The file with the debugging information only has the addresses.
            let (offset, file_size) = if has_image {
                (segment.offset, segment.file_size)
            } else {
                (0, 0)
            };
            put(
                &mut out,
                &ProgramHeader {
                    p_type: U32::new(LE, segment.p_type),
                    p_flags: U32::new(LE, segment.flags),
                    p_offset: U64::new(LE, offset),
                    p_vaddr: U64::new(LE, segment.address),
                    p_paddr: U64::new(LE, segment.address),
                    p_filesz: U64::new(LE, file_size),
                    p_memsz: U64::new(LE, segment.memory_size),
                    p_align: U64::new(LE, segment.align),
                },
            );
        }
        Ok(out)
    }
}
