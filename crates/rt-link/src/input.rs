//! The objects and the shared libraries of the link, with their sections and symbols.

use std::collections::HashMap;

use rt_object::LittleEndian as LE;
use rt_object::elf::{self, SectionType, SymbolSection};
use rt_object::read::elf::{ElfFile, Rela, SectionHeader, Sym, SymbolTable};
use rt_object::read::{SectionIndex, SymbolIndex, Table};

use crate::{Error, Result, text};

/// A section of an object.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Section<'data> {
    pub(crate) name: &'data [u8],
    pub(crate) sh_type: SectionType,
    pub(crate) flags: elf::SectionFlags,
    pub(crate) align: u64,
    pub(crate) entsize: u64,
    pub(crate) size: u64,
    /// Empty for a section without bytes in the file.
    pub(crate) data: &'data [u8],
    pub(crate) relas: Table<'data, Rela>,
    /// Another object has the same COMDAT group, or the linker has no use for the section.
    pub(crate) discarded: bool,
    /// Something needs it.
    pub(crate) live: bool,
}

impl Section<'_> {
    pub(crate) fn is(&self, flag: elf::SectionFlags) -> bool {
        self.flags.contains(flag)
    }

    /// It is in the memory of the program.
    pub(crate) fn is_alloc(&self) -> bool {
        self.is(elf::SHF_ALLOC)
    }

    /// The parts of the section go to the output one by one, without the repeated ones.
    pub(crate) fn is_merged(&self) -> bool {
        let ends = self.data.len() as u64 == self.size
            && self.entsize > 0
            && self.size.is_multiple_of(self.entsize);
        self.is(elf::SHF_MERGE) && !self.is(elf::SHF_WRITE) && ends && self.relas.is_empty()
    }
}

/// An object.
#[derive(Debug)]
pub(crate) struct Object<'data> {
    /// The name that the errors say.
    pub(crate) name: String,
    pub(crate) sections: Vec<Section<'data>>,
    pub(crate) symbols: SymbolTable<'data>,
    /// The groups: the name of the group and its sections.
    pub(crate) groups: Vec<(&'data [u8], Vec<usize>)>,
}

impl<'data> Object<'data> {
    pub(crate) fn parse(name: String, file: &ElfFile<'data>) -> Result<Self> {
        let error = |error| Error::of(&name, error);
        let data = file.data();
        let table = file.sections();
        let mut sections = Vec::with_capacity(table.len());
        for (_, header) in table.enumerate() {
            sections.push(section(file, &header).map_err(error)?);
        }
        let symbols = table.symbols(data, elf::SHT_SYMTAB).map_err(error)?;
        let mut groups = Vec::new();
        for (_, header) in table.enumerate() {
            if let Some((entries, _)) = header.rela(data).map_err(error)? {
                let target = sections.get_mut(header.info_link().0);
                target
                    .ok_or_else(|| Error::of(&name, "relocations of no section"))?
                    .relas = entries;
            }
            // LLVM writes the profile of the calls with them, in a section that is for the linker alone.
            let is_of_none = |at: SectionIndex| {
                at.0 != 0 && sections.get(at.0).is_some_and(|section| section.discarded)
            };
            if header.sh_type.get(LE) == elf::SHT_REL && !is_of_none(header.info_link()) {
                return Err(Error::of(
                    &name,
                    "relocations without addends are not supported",
                ));
            }
            let Some((flag, members)) = header.group(data).map_err(error)? else {
                continue;
            };
            if flag == elf::GRP_COMDAT {
                let signature = symbols
                    .symbol(SymbolIndex(header.info_link().0))
                    .and_then(|symbol| symbols.symbol_name(&symbol))
                    .map_err(error)?;
                let members = members
                    .iter()
                    .map(|member| member.get(LE) as usize)
                    .collect();
                groups.push((signature, members));
            }
        }
        Ok(Self {
            name,
            sections,
            symbols,
            groups,
        })
    }

    /// The symbol of a relocation, with its index.
    pub(crate) fn symbol(&self, index: usize) -> Result<Sym> {
        if index == 0 {
            // A relocation without symbol.
            return Ok(Sym::default());
        }
        self.symbols
            .symbol(SymbolIndex(index))
            .map_err(|error| Error::of(&self.name, error))
    }

    pub(crate) fn symbol_name(&self, symbol: &Sym) -> Result<&'data [u8]> {
        self.symbols
            .symbol_name(symbol)
            .map_err(|error| Error::of(&self.name, error))
    }

    /// The section of a symbol that is in one.
    pub(crate) fn symbol_section(&self, symbol: &Sym, index: usize) -> Result<Option<usize>> {
        let section = self
            .symbols
            .symbol_section(symbol, SymbolIndex(index))
            .map_err(|error| Error::of(&self.name, error))?;
        match section {
            Some(SectionIndex(section)) if section >= self.sections.len() => {
                Err(Error::of(&self.name, "a symbol of no section"))
            }
            section => Ok(section.map(|section| section.0)),
        }
    }
}

fn section<'data>(
    file: &ElfFile<'data>,
    header: &SectionHeader,
) -> rt_object::read::Result<Section<'data>> {
    let name = file.sections().section_name(header)?;
    let sh_type = header.sh_type.get(LE);
    let flags = header.sh_flags.get(LE);
    Ok(Section {
        name,
        sh_type,
        flags,
        align: header.sh_addralign.get(LE).max(1),
        entsize: header.sh_entsize.get(LE),
        size: header.sh_size.get(LE),
        data: header.data(file.data())?,
        relas: Table::default(),
        discarded: is_ignored(name, sh_type, flags),
        live: false,
    })
}

/// The sections that say something to the linker or to other tools, or that it writes itself.
fn is_ignored(name: &[u8], sh_type: SectionType, flags: elf::SectionFlags) -> bool {
    let content = matches!(
        sh_type,
        elf::SHT_PROGBITS
            | elf::SHT_NOBITS
            | elf::SHT_NOTE
            | elf::SHT_INIT_ARRAY
            | elf::SHT_FINI_ARRAY
            | elf::SHT_PREINIT_ARRAY
            | elf::SHT_X86_64_UNWIND
    );
    !content
        || flags.contains(elf::SHF_EXCLUDE)
        // The protection that this note asks for needs that every object asks for it.
        || matches!(name, b".note.GNU-stack" | b".note.gnu.property")
}

/// A symbol of a shared library.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedSymbol<'data> {
    pub(crate) sym: Sym,
    /// The name and the hash of its version.
    pub(crate) version: Option<(&'data [u8], u32)>,
}

/// A shared library.
#[derive(Debug)]
pub(crate) struct Library<'data> {
    /// The name with which the loader looks for it.
    pub(crate) soname: &'data [u8],
    pub(crate) symbols: HashMap<&'data [u8], SharedSymbol<'data>>,
}

impl<'data> Library<'data> {
    pub(crate) fn parse(name: &'data str, file: &ElfFile<'data>) -> Result<Self> {
        Self::read(name, file).map_err(|error| Error::of(name, error))
    }

    fn read(name: &'data str, file: &ElfFile<'data>) -> rt_object::read::Result<Self> {
        let (data, sections) = (file.data(), file.sections());
        let dynamic = sections.dynamic_table(data)?;
        let soname = match dynamic.iter().find(|entry| entry.tag == elf::DT_SONAME) {
            Some(entry) => dynamic.string(entry)?,
            None => name.rsplit('/').next().unwrap_or(name).as_bytes(),
        };
        let versions = sections.versions(data)?;
        let table = sections.symbols(data, elf::SHT_DYNSYM)?;
        let mut symbols = HashMap::new();
        for (index, sym) in table.enumerate().skip(1) {
            let version = versions.version_index(index);
            let defined = sym.st_shndx.get(LE) != elf::SHN_UNDEF;
            // The hidden versions are the old ones, for the programs that were linked with them.
            if !defined || sym.st_bind() == elf::STB_LOCAL || version.is_hidden() {
                continue;
            }
            let version = versions.version(version.index())?;
            let version = version.map(|version| (version.name(), version.hash()));
            symbols.insert(table.symbol_name(&sym)?, SharedSymbol { sym, version });
        }
        Ok(Self { soname, symbols })
    }
}

/// A common symbol: C variables without a value that several objects can define.
pub(crate) fn is_common(section: SymbolSection) -> bool {
    section == elf::SHN_COMMON
}

/// The largest section, far from the limits of the arithmetic of addresses.
pub(crate) const MAX_SIZE: u64 = 1 << 40;

/// Refuses the sections of which the linker would make a wrong program.
pub(crate) fn check(object: &Object<'_>) -> Result<()> {
    for section in object.sections.iter().filter(|section| !section.discarded) {
        let problem = if section.size > MAX_SIZE || section.align > MAX_SIZE {
            "is too large"
        } else if section.is(elf::SHF_COMPRESSED) {
            "is compressed"
        } else if section.name.starts_with(b".ctors") || section.name.starts_with(b".dtors") {
            "has constructors in the old format"
        } else if !section.align.is_power_of_two() {
            "has an alignment that is not a power of two"
        } else {
            continue;
        };
        let name = text(section.name);
        return Err(Error::of(
            &object.name,
            format!("the section {name} {problem}"),
        ));
    }
    Ok(())
}
