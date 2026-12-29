//! The inputs of the tests: objects, archives and shared libraries.

use rt_link::{Input, Options, Output};
use rt_object::elf::{self, RelocationType, SectionType, SymbolBind, SymbolInfo, SymbolType};
use rt_object::write::elf::{FileHeader, Sym, Verdef, Writer};
use rt_object::write::{
    Comdat, Object, Relocation, SectionId, SectionKind, Symbol, SymbolId, SymbolSection,
};
use rt_object::{
    Architecture, BinaryFormat, ComdatKind, Endianness, RelocationFlags, SectionFlags, SymbolFlags,
    SymbolKind, SymbolScope,
};

use crate::image::Image;

pub const X86: Architecture = Architecture::X86_64;
pub const ARM: Architecture = Architecture::Aarch64;

pub const READ: elf::SectionFlags = elf::SHF_ALLOC;
pub const WRITE: elf::SectionFlags = elf::SectionFlags(elf::SHF_ALLOC.0 | elf::SHF_WRITE.0);
pub const CODE: elf::SectionFlags = elf::SectionFlags(elf::SHF_ALLOC.0 | elf::SHF_EXECINSTR.0);
pub const TLS: elf::SectionFlags = elf::SectionFlags(WRITE.0 | elf::SHF_TLS.0);
pub const NONE: elf::SectionFlags = elf::SectionFlags(0);

/// An object of the link.
pub struct Unit(pub Object<'static>);

impl Unit {
    pub fn new(architecture: Architecture) -> Self {
        Self(Object::new(
            BinaryFormat::Elf,
            architecture,
            Endianness::Little,
        ))
    }

    pub fn section(
        &mut self,
        name: &str,
        sh_type: SectionType,
        sh_flags: elf::SectionFlags,
        align: u64,
        data: &[u8],
    ) -> SectionId {
        let name = name.as_bytes().to_vec();
        // The writer gives the size of the parts, one byte, to the sections of strings.
        let kind = if sh_flags.contains(elf::SHF_STRINGS) {
            SectionKind::OtherString
        } else {
            SectionKind::Data
        };
        let id = self.0.add_section(Vec::new(), name, kind);
        self.0.append_section_data(id, data, align);
        *self.0.section_flags_mut(id) = SectionFlags::Elf { sh_type, sh_flags };
        id
    }

    pub fn data(&mut self, name: &str, flags: elf::SectionFlags, data: &[u8]) -> SectionId {
        self.section(name, elf::SHT_PROGBITS, flags, 8, data)
    }

    pub fn code(&mut self, name: &str, data: &[u8]) -> SectionId {
        self.section(name, elf::SHT_PROGBITS, CODE, 16, data)
    }

    /// A section without bytes in the file.
    pub fn space(
        &mut self,
        name: &str,
        sh_flags: elf::SectionFlags,
        align: u64,
        size: u64,
    ) -> SectionId {
        let kind = SectionKind::UninitializedData;
        let name = name.as_bytes().to_vec();
        let id = self.0.add_section(Vec::new(), name, kind);
        self.0.append_section_bss(id, size, align);
        let sh_type = elf::SHT_NOBITS;
        *self.0.section_flags_mut(id) = SectionFlags::Elf { sh_type, sh_flags };
        id
    }

    pub fn symbol(
        &mut self,
        name: &str,
        (bind, kind): (SymbolBind, SymbolType),
        section: SymbolSection,
        value: u64,
        size: u64,
    ) -> SymbolId {
        self.0.add_symbol(Symbol {
            name: name.as_bytes().to_vec(),
            value,
            size,
            kind: SymbolKind::Data,
            scope: SymbolScope::Dynamic,
            weak: false,
            section,
            flags: SymbolFlags::Elf {
                st_info: SymbolInfo::new(bind, kind),
                st_other: elf::SymbolOther(0),
            },
        })
    }

    /// A global definition.
    pub fn define(&mut self, name: &str, section: SectionId, value: u64) -> SymbolId {
        let kind = (elf::STB_GLOBAL, elf::STT_NOTYPE);
        self.symbol(name, kind, SymbolSection::Section(section), value, 0)
    }

    pub fn undefined(&mut self, name: &str) -> SymbolId {
        let kind = (elf::STB_GLOBAL, elf::STT_NOTYPE);
        self.symbol(name, kind, SymbolSection::Undefined, 0, 0)
    }

    pub fn weak(&mut self, name: &str) -> SymbolId {
        let kind = (elf::STB_WEAK, elf::STT_NOTYPE);
        self.symbol(name, kind, SymbolSection::Undefined, 0, 0)
    }

    pub fn relocate(
        &mut self,
        section: SectionId,
        offset: u64,
        symbol: SymbolId,
        r_type: RelocationType,
        addend: i64,
    ) {
        let relocation = Relocation {
            offset,
            symbol,
            addend,
            flags: RelocationFlags::Elf { r_type },
        };
        self.0
            .add_relocation(section, relocation)
            .expect("a relocation of ELF");
    }

    pub fn comdat(&mut self, symbol: SymbolId, sections: &[SectionId]) {
        self.0.add_comdat(Comdat {
            kind: ComdatKind::Any,
            symbol,
            sections: sections.to_vec(),
        });
    }

    pub fn finish(&self) -> Vec<u8> {
        self.0.write().expect("an object")
    }
}

/// An object whose `_start` is `code`, with the section of the code.
pub fn start(architecture: Architecture, code: &[u8]) -> (Unit, SectionId) {
    let mut unit = Unit::new(architecture);
    let section = unit.code(".text._start", code);
    unit.define("_start", section, 0);
    (unit, section)
}

/// The words of a program of AArch64.
pub fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// A GNU archive whose table of symbols says the symbols of each member.
pub fn archive(members: &[(&str, &[&str], Vec<u8>)]) -> Vec<u8> {
    let header = |name: &str, size: usize| {
        format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{size:<10}`\n", 0, 0, 0, 644)
    };
    let count: usize = members.iter().map(|member| member.1.len()).sum();
    let names: Vec<u8> = members
        .iter()
        .flat_map(|member| member.1)
        .flat_map(|name| [name.as_bytes(), &[0]].concat())
        .collect();
    let table = (4 + 4 * count + names.len()).next_multiple_of(2);
    let mut offset = 8 + 60 + table;
    let mut symbols = (count as u32).to_be_bytes().to_vec();
    for (_, defined, data) in members {
        for _ in *defined {
            symbols.extend((offset as u32).to_be_bytes());
        }
        offset += 60 + data.len().next_multiple_of(2);
    }
    symbols.extend(names);
    symbols.resize(table, 0);
    let mut out = b"!<arch>\n".to_vec();
    out.extend(header("/", table).bytes());
    out.extend(symbols);
    for (name, _, data) in members {
        out.extend(header(&format!("{name}/"), data.len()).bytes());
        out.extend(data);
        out.resize(out.len().next_multiple_of(2), 0);
    }
    out
}

/// A symbol of a shared library, with its version if it has one.
pub type Export<'a> = (&'a str, SymbolType, Option<&'a str>);

/// A shared library. A version whose name starts with `-` is an old one.
pub fn library(machine: elf::Machine, soname: Option<&str>, exports: &[Export<'_>]) -> Vec<u8> {
    let mut versions: Vec<&str> = exports.iter().filter_map(|export| export.2).collect();
    versions.dedup();
    let mut bytes = Vec::new();
    let mut writer = Writer::new(Endianness::Little, true, &mut bytes);
    let base = writer.add_dynamic_string(b"base");
    let file = soname.map(|name| writer.add_dynamic_string(name.as_bytes()));
    let names: Vec<_> = exports
        .iter()
        .map(|export| writer.add_dynamic_string(export.0.as_bytes()))
        .collect();
    let version_names: Vec<_> = versions
        .iter()
        .map(|name| writer.add_dynamic_string(name.trim_start_matches('-').as_bytes()))
        .collect();
    let count = versions.len() as u16;
    writer.reserve_file_header();
    writer.reserve_null_dynamic_symbol_index();
    for _ in exports {
        writer.reserve_dynamic_symbol_index();
    }
    writer.reserve_dynsym();
    writer.reserve_dynstr().expect("the strings");
    writer.reserve_dynamic(1 + usize::from(file.is_some()));
    if count > 0 {
        writer.reserve_gnu_versym();
        writer.reserve_gnu_verdef(count + 1, versions.len() + 1);
    }
    writer.reserve_null_section_index();
    writer.reserve_dynsym_section_index();
    writer.reserve_dynstr_section_index();
    writer.reserve_dynamic_section_index();
    if count > 0 {
        writer.reserve_gnu_versym_section_index();
        writer.reserve_gnu_verdef_section_index();
    }
    writer.reserve_shstrtab_section_index();
    writer.reserve_shstrtab().expect("the names");
    writer.reserve_section_headers();

    let header = FileHeader {
        os_abi: elf::ELFOSABI_SYSV,
        abi_version: 0,
        e_type: elf::ET_DYN,
        e_machine: machine,
        e_entry: 0,
        e_flags: elf::FileFlags(0),
    };
    writer.write_file_header(&header).expect("the header");
    writer.write_null_dynamic_symbol();
    for (&(_, kind, _), &name) in exports.iter().zip(&names) {
        let st_name = writer.dynamic_string_offset(Some(name));
        writer.write_dynamic_symbol(&Sym {
            st_name,
            section: None,
            st_info: SymbolInfo::new(elf::STB_GLOBAL, kind),
            st_other: elf::SymbolOther(0),
            st_shndx: elf::SHN_ABS,
            st_value: 0,
            st_size: 8,
        });
    }
    writer.write_dynstr();
    writer.write_align_dynamic();
    if let Some(file) = file {
        writer
            .write_dynamic_string(elf::DT_SONAME, file)
            .expect("an entry");
    }
    writer.write_dynamic(elf::DT_NULL, 0).expect("an entry");
    if count > 0 {
        writer.write_null_gnu_versym();
        for (_, _, version) in exports {
            let index = version.map_or(1, |version| {
                let position = versions.iter().position(|name| *name == version);
                let hidden = if version.starts_with('-') { 0x8000 } else { 0 };
                (position.expect("a version") as u16 + 2) | hidden
            });
            writer.write_gnu_versym(elf::VersymIndex(index));
        }
        writer.write_align_gnu_verdef();
        for (position, name) in [base].iter().chain(&version_names).enumerate() {
            let name = writer.dynamic_string_offset(Some(*name));
            let hash = position.checked_sub(1).map_or(0, |version| {
                elf::hash(versions[version].trim_start_matches('-').as_bytes())
            });
            writer.write_gnu_verdef(&Verdef {
                version: elf::VER_DEF_CURRENT,
                flags: elf::VersionFlags(0),
                index: elf::VersionIndex(position as u16 + 1),
                aux_count: 1,
                name,
                hash,
            });
        }
    }
    writer.write_shstrtab();
    writer.write_null_section_header();
    writer.write_dynsym_section_header(0, 1);
    writer.write_dynstr_section_header(0);
    writer.write_dynamic_section_header(0);
    if count > 0 {
        writer.write_gnu_versym_section_header(0);
        writer.write_gnu_verdef_section_header(0);
    }
    writer.write_shstrtab_section_header();
    bytes
}

pub fn try_link(options: &Options<'_>, inputs: &[(&str, &[u8])]) -> Result<Output, rt_link::Error> {
    let inputs: Vec<_> = inputs
        .iter()
        .map(|&(name, data)| Input {
            name,
            data,
            exports: None,
        })
        .collect();
    rt_link::link(options, &inputs)
}

/// A static executable of some objects.
pub fn link(units: &[&Unit]) -> Image {
    let files: Vec<_> = units.iter().map(|unit| unit.finish()).collect();
    let inputs: Vec<_> = files.iter().map(|file| ("a.o", &file[..])).collect();
    let output = try_link(&Options::default(), &inputs).expect("a link");
    assert!(output.debug.is_none());
    Image::new(output.executable)
}

/// The error of a static link.
pub fn error(units: &[&Unit]) -> String {
    let files: Vec<_> = units.iter().map(|unit| unit.finish()).collect();
    let names: Vec<_> = (0..files.len()).map(|index| format!("{index}.o")).collect();
    let inputs: Vec<_> = names
        .iter()
        .map(String::as_str)
        .zip(files.iter().map(Vec::as_slice))
        .collect();
    let error = try_link(&Options::default(), &inputs).expect_err("an error");
    error.to_string()
}
