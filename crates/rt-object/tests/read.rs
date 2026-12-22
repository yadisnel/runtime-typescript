//! Reads back what the writer writes: the ELF round trips of `object`, a shared library with versions and damaged files.

use rt_object::read::elf::ElfFile;
use rt_object::read::{SectionIndex, SymbolIndex};
use rt_object::write::elf::{FileHeader, ProgramHeader, Sym, Verdef, Vernaux, Verneed, Writer};
use rt_object::write::{self, Comdat, Object, Relocation, StandardSection, Symbol, SymbolSection};
use rt_object::{
    Architecture, BinaryFormat, ComdatKind, Endianness, LittleEndian as LE, RelocationEncoding,
    RelocationFlags, RelocationKind, SymbolFlags, SymbolKind, SymbolScope, elf,
};

const HEADER: FileHeader = FileHeader {
    os_abi: elf::ELFOSABI_SYSV,
    abi_version: 0,
    e_type: elf::ET_DYN,
    e_machine: elf::EM_X86_64,
    e_entry: 0,
    e_flags: elf::FileFlags(0),
};

fn object() -> Object<'static> {
    Object::new(BinaryFormat::Elf, Architecture::X86_64, Endianness::Little)
}

fn text_symbol(name: &str, value: u64, size: u64, section: SymbolSection) -> Symbol {
    Symbol {
        name: name.as_bytes().to_vec(),
        value,
        size,
        kind: SymbolKind::Text,
        scope: SymbolScope::Linkage,
        weak: false,
        section,
        flags: SymbolFlags::None,
    }
}

fn names(file: &ElfFile<'_>) -> Vec<String> {
    let sections = file.sections();
    sections
        .enumerate()
        .map(|(_, section)| sections.section_name(&section).expect("a name"))
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

#[test]
fn phnum_overflow() {
    for count in 0xfffe..0x10001 {
        let mut bytes = Vec::new();
        let mut writer = Writer::new(Endianness::Little, true, &mut bytes);
        writer.reserve_file_header();
        writer.reserve_program_headers(count);
        writer.reserve_null_section_index();
        writer.reserve_shstrtab_section_index();
        writer.reserve_shstrtab().unwrap();
        writer.reserve_section_headers();

        writer.write_file_header(&HEADER).unwrap();
        writer.write_align_program_headers();
        for _ in 0..count {
            writer.write_program_header(&ProgramHeader {
                p_type: elf::PT_NOTE,
                p_flags: elf::ProgramFlags(0),
                p_offset: 0,
                p_vaddr: 0,
                p_paddr: 0,
                p_filesz: 0,
                p_memsz: 0,
                p_align: 0,
            });
        }
        writer.write_shstrtab();
        writer.write_null_section_header();
        writer.write_shstrtab_section_header();

        let file = ElfFile::parse(&bytes).unwrap();
        assert_eq!(file.header().e_machine.get(LE), elf::EM_X86_64);
        assert_eq!(file.segments().len(), count as usize);
        assert_eq!(file.data().len(), bytes.len());
    }
}

/// More sections than a header and a symbol can number: `e_shnum`, `e_shstrndx` and `st_shndx` are extended.
#[test]
fn symtab_shndx() {
    let mut object = object();
    for i in 0..0x10000 {
        let name = format!("func{i}");
        let section = object.add_subsection(StandardSection::Text, name.as_bytes());
        let offset = object.append_section_data(section, &[0xcc], 1);
        object.add_symbol(text_symbol(
            &name,
            offset,
            1,
            SymbolSection::Section(section),
        ));
    }
    let bytes = object.write().unwrap();

    let file = ElfFile::parse(&bytes).unwrap();
    let symbols = file.sections().symbols(&bytes, elf::SHT_SYMTAB).unwrap();
    assert_eq!(symbols.len(), 0x10001);
    for (index, symbol) in symbols.enumerate().skip(1) {
        let section = symbols.symbol_section(&symbol, index).unwrap();
        assert_eq!(section, Some(SectionIndex(index.0)));
    }
    let last = file.sections().section(SectionIndex(0x10000)).unwrap();
    let name = file.sections().section_name(&last).unwrap();
    assert_eq!(name, b".text.func65535");
}

#[test]
fn empty_symtab() {
    let bytes = object().write().unwrap();
    let file = ElfFile::parse(&bytes).unwrap();
    let (_, symtab) = file.sections().section_by_name(b".symtab").unwrap();
    assert_eq!(symtab.sh_size.get(LE), 24);
    let (_, strtab) = file.sections().section_by_name(b".strtab").unwrap();
    assert_eq!(strtab.sh_size.get(LE), 1);
}

#[test]
fn sections_symbols_and_relocations() {
    let mut object = object();
    object.add_file_symbol(b"file.c".to_vec());
    let text = object.section_id(StandardSection::Text);
    object.append_section_data(text, &[1; 30], 4);
    let offset = object.append_section_data(text, &[1; 30], 4);
    assert_eq!(offset, 32);
    let symbol = object.add_symbol(text_symbol(
        "func1",
        offset,
        32,
        SymbolSection::Section(text),
    ));
    object.add_symbol(text_symbol("other", 0, 0, SymbolSection::Undefined));
    let relocation = Relocation {
        offset: 8,
        symbol,
        addend: -3,
        flags: RelocationFlags::Generic {
            kind: RelocationKind::Absolute,
            encoding: RelocationEncoding::Generic,
            size: 64,
        },
    };
    object.add_relocation(text, relocation).unwrap();
    let bss = object.section_id(StandardSection::UninitializedData);
    object.append_section_bss(bss, 0x1000, 4);

    let bytes = object.write().unwrap();
    let file = ElfFile::parse(&bytes).unwrap();
    let sections = file.sections();
    assert_eq!(
        names(&file)[..4],
        ["", ".text", ".rela.text", ".bss"].map(String::from)
    );
    let (text_index, text) = sections.section_by_name(b".text").unwrap();
    assert_eq!(text.sh_flags.get(LE), elf::SHF_ALLOC | elf::SHF_EXECINSTR);
    let data = text.data(&bytes).unwrap();
    assert_eq!(
        (data.len(), &data[..30], &data[32..]),
        (62, &[1; 30][..], &[1; 30][..])
    );
    assert!(text.rela(&bytes).unwrap().is_none());
    assert!(text.group(&bytes).unwrap().is_none());
    let (_, bss) = sections.section_by_name(b".bss").unwrap();
    assert_eq!(
        (bss.sh_size.get(LE), bss.data(&bytes)),
        (0x1000, Ok(&[][..]))
    );

    let symbols = sections.symbols(&bytes, elf::SHT_SYMTAB).unwrap();
    let found: Vec<_> = symbols
        .enumerate()
        .map(|(index, symbol)| {
            let name = symbols.symbol_name(&symbol).unwrap();
            let section = symbols.symbol_section(&symbol, index).unwrap();
            (name, symbol.st_type(), symbol.st_value.get(LE), section)
        })
        .collect();
    assert_eq!(found[1], (&b"file.c"[..], elf::STT_FILE, 0, None));
    assert!(found.contains(&(&b"func1"[..], elf::STT_FUNC, 32, Some(text_index))));
    assert!(
        found
            .iter()
            .any(|(name, _, _, section)| *name == b"other" && section.is_none())
    );

    let (_, rela) = sections.section_by_name(b".rela.text").unwrap();
    assert_eq!(rela.info_link(), text_index);
    let (relocations, linked) = rela.rela(&bytes).unwrap().unwrap();
    assert_eq!(linked, sections.section_by_name(b".symtab").unwrap().0);
    let relocation = relocations.get(0).unwrap();
    assert_eq!((relocations.len(), relocation.r_offset.get(LE)), (1, 8));
    assert_eq!(relocation.r_type(LE, false), elf::R_X86_64_64);
    assert_eq!(relocation.r_addend.get(LE), -3);
    let target = SymbolIndex(relocation.r_sym(LE, false) as usize);
    let target = symbols.symbol(target).unwrap();
    assert_eq!(symbols.symbol_name(&target), Ok(&b"func1"[..]));
}

#[test]
fn comdat() {
    let mut object = object();
    let text = object.add_subsection(StandardSection::Text, b"s1");
    let offset = object.append_section_data(text, &[0, 1, 2, 3], 4);
    let data = object.add_subsection(StandardSection::Data, b"s1");
    object.append_section_data(data, &[0, 1, 2, 3], 4);
    let symbol = object.add_symbol(text_symbol("s1", offset, 4, SymbolSection::Section(text)));
    object.add_comdat(Comdat {
        kind: ComdatKind::Any,
        symbol,
        sections: vec![text, data],
    });
    let bytes = object.write().unwrap();

    let file = ElfFile::parse(&bytes).unwrap();
    let sections = file.sections();
    let (_, group) = sections.section_by_name(b".group").unwrap();
    let (flags, members) = group.group(&bytes).unwrap().unwrap();
    assert_eq!(flags, elf::GRP_COMDAT);
    let members: Vec<_> = members
        .iter()
        .map(|index| SectionIndex(index.get(LE) as usize))
        .map(|index| {
            sections
                .section_name(&sections.section(index).unwrap())
                .unwrap()
        })
        .collect();
    assert_eq!(members, [b".text.s1", b".data.s1"]);
    let symbols = sections.symbols(&bytes, elf::SHT_SYMTAB).unwrap();
    let signature = symbols.symbol(SymbolIndex(group.info_link().0)).unwrap();
    assert_eq!(symbols.symbol_name(&signature), Ok(&b"s1"[..]));
}

/// A library that defines `one` with version `V_1` and needs `two` with version `V_2` of `libtwo.so`.
fn shared_library() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut writer = Writer::new(Endianness::Little, true, &mut bytes);
    let strings = ["libone.so", "libtwo.so", "one", "two", "V_1", "V_2"];
    let ids = strings.map(|name| writer.add_dynamic_string(name.as_bytes()));
    writer.reserve_file_header();
    writer.reserve_null_dynamic_symbol_index();
    writer.reserve_dynamic_symbol_index();
    writer.reserve_dynamic_symbol_index();
    writer.reserve_dynsym();
    writer.reserve_dynstr().unwrap();
    writer.reserve_dynamic(3);
    writer.reserve_gnu_versym();
    writer.reserve_gnu_verdef(2, 2);
    writer.reserve_gnu_verneed(1, 1);
    writer.reserve_null_section_index();
    writer.reserve_dynsym_section_index();
    writer.reserve_dynstr_section_index();
    writer.reserve_dynamic_section_index();
    writer.reserve_gnu_versym_section_index();
    writer.reserve_gnu_verdef_section_index();
    writer.reserve_gnu_verneed_section_index();
    writer.reserve_shstrtab_section_index();
    writer.reserve_shstrtab().unwrap();
    writer.reserve_section_headers();

    writer.write_file_header(&HEADER).unwrap();
    writer.write_null_dynamic_symbol();
    let [one_file, two_file, one, two, v1, v2] =
        ids.map(|id| writer.dynamic_string_offset(Some(id)));
    for (st_name, st_shndx) in [(one, elf::SHN_ABS), (two, elf::SHN_UNDEF)] {
        writer.write_dynamic_symbol(&Sym {
            st_name,
            section: None,
            st_info: elf::SymbolInfo::new(elf::STB_GLOBAL, elf::STT_FUNC),
            st_other: elf::SymbolOther(0),
            st_shndx,
            st_value: 0,
            st_size: 0,
        });
    }
    writer.write_dynstr();
    writer.write_align_dynamic();
    writer.write_dynamic_string(elf::DT_SONAME, ids[0]).unwrap();
    writer.write_dynamic_string(elf::DT_NEEDED, ids[1]).unwrap();
    writer.write_dynamic(elf::DT_NULL, 0).unwrap();
    writer.write_null_gnu_versym();
    writer.write_gnu_versym(elf::VersymIndex(2));
    writer.write_gnu_versym(elf::VersymIndex(3));
    writer.write_align_gnu_verdef();
    for (flags, index, name) in [
        (elf::VER_FLG_BASE, 1, one_file),
        (elf::VersionFlags(0), 2, v1),
    ] {
        writer.write_gnu_verdef(&Verdef {
            version: elf::VER_DEF_CURRENT,
            flags,
            index: elf::VersionIndex(index),
            aux_count: 1,
            name,
            hash: elf::hash(b"V_1"),
        });
    }
    writer.write_align_gnu_verneed();
    writer.write_gnu_verneed(&Verneed {
        version: elf::VER_NEED_CURRENT,
        aux_count: 1,
        file: two_file,
    });
    writer.write_gnu_vernaux(&Vernaux {
        flags: elf::VersionFlags(0),
        index: elf::VersionIndex(3),
        name: v2,
        hash: elf::hash(b"V_2"),
    });
    writer.write_shstrtab();
    writer.write_null_section_header();
    writer.write_dynsym_section_header(0, 1);
    writer.write_dynstr_section_header(0);
    writer.write_dynamic_section_header(0);
    writer.write_gnu_versym_section_header(0);
    writer.write_gnu_verdef_section_header(0);
    writer.write_gnu_verneed_section_header(0);
    writer.write_shstrtab_section_header();
    bytes
}

#[test]
fn dynamic_entries_and_versions() {
    let bytes = shared_library();
    let file = ElfFile::parse(&bytes).unwrap();
    let dynamic = file.sections().dynamic_table(&bytes).unwrap();
    let entries: Vec<_> = dynamic
        .iter()
        .map(|entry| (entry.tag, dynamic.string(entry).unwrap()))
        .collect();
    assert_eq!(
        entries,
        [
            (elf::DT_SONAME, &b"libone.so"[..]),
            (elf::DT_NEEDED, &b"libtwo.so"[..])
        ]
    );

    let versions = file.sections().versions(&bytes).unwrap();
    assert!(!versions.is_empty());
    let version = |index| {
        let index = versions.version_index(SymbolIndex(index)).index();
        let version = versions.version(index).unwrap()?;
        Some((version.name(), version.hash(), version.file()))
    };
    assert_eq!(version(0), None);
    assert_eq!(version(1), Some((&b"V_1"[..], elf::hash(b"V_1"), None)));
    let library = Some(&b"libtwo.so"[..]);
    assert_eq!(version(2), Some((&b"V_2"[..], elf::hash(b"V_2"), library)));
    // A symbol after the last one of the table is global.
    assert_eq!(version(3), None);
    assert!(versions.version(elf::VersionIndex(4)).is_err());
}

#[test]
fn a_file_without_dynamic_sections() {
    let bytes = object().write().unwrap();
    let file = ElfFile::parse(&bytes).unwrap();
    let sections = file.sections();
    assert_eq!(sections.dynamic_table(&bytes).unwrap().iter().count(), 0);
    assert!(sections.versions(&bytes).unwrap().is_empty());
    assert!(
        sections
            .symbols(&bytes, elf::SHT_DYNSYM)
            .unwrap()
            .is_empty()
    );
    assert!(!sections.is_empty());
    assert!(sections.section(SectionIndex(0)).is_err());
    assert!(sections.section(SectionIndex(sections.len())).is_err());
}

/// Everything the readers can give for a file.
fn read_all(bytes: &[u8]) -> rt_object::read::Result<()> {
    let file = ElfFile::parse(bytes)?;
    let sections = file.sections();
    for (index, section) in sections.enumerate() {
        let _ = (
            sections.section_name(&section),
            sections.strings(bytes, index),
        );
        let _ = section.data(bytes);
        if let Ok(Some((relocations, _))) = section.rela(bytes) {
            relocations.iter().for_each(drop);
        }
        if let Ok(Some((_, members))) = section.group(bytes) {
            members.iter().for_each(drop);
        }
    }
    for kind in [elf::SHT_SYMTAB, elf::SHT_DYNSYM] {
        if let Ok(symbols) = sections.symbols(bytes, kind) {
            for (index, symbol) in symbols.enumerate() {
                let _ = symbols.symbol_section(&symbol, index);
                let _ = symbols.symbol_name(&symbol);
            }
        }
    }
    if let Ok(dynamic) = sections.dynamic_table(bytes) {
        for entry in dynamic.iter() {
            let _ = dynamic.string(entry);
        }
    }
    if let Ok(versions) = sections.versions(bytes) {
        for index in 0..5 {
            let _ = versions.version(versions.version_index(SymbolIndex(index)).index());
        }
    }
    Ok(())
}

/// A file cut at every length, and with every byte changed to values at the limits, gives an error or a wrong answer,
/// never a panic.
#[test]
fn damaged_files() {
    let mut comdat = object();
    let text = comdat.add_subsection(StandardSection::Text, b"s1");
    comdat.append_section_data(text, &[0, 1, 2, 3], 4);
    let symbol = comdat.add_symbol(text_symbol("s1", 0, 4, SymbolSection::Section(text)));
    comdat.add_comdat(write::Comdat {
        kind: ComdatKind::Any,
        symbol,
        sections: vec![text],
    });
    for bytes in [comdat.write().unwrap(), shared_library()] {
        read_all(&bytes).unwrap();
        for len in 0..bytes.len() {
            // The headers of the sections are at the end.
            assert!(read_all(&bytes[..len]).is_err(), "{len} bytes");
        }
        for index in 0..bytes.len() {
            for value in [0, 1, 0x7f, 0x80, 0xff] {
                let mut damaged = bytes.clone();
                damaged[index] = value;
                let _ = read_all(&damaged);
            }
        }
    }
}

fn patched(bytes: &[u8], offset: usize, value: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes[offset..offset + value.len()].copy_from_slice(value);
    bytes
}

#[test]
fn errors_of_the_header() {
    let bytes = object().write().unwrap();
    let error = |offset, value: &[u8]| {
        let bytes = patched(&bytes, offset, value);
        ElfFile::parse(&bytes).expect_err("an error").to_string()
    };
    for (offset, value) in [(0, 0), (4, 1), (5, 2), (6, 0)] {
        assert_eq!(error(offset, &[value]), "Unsupported ELF header");
    }
    let xnum = elf::PN_XNUM.to_le_bytes();
    // A program header table outside the file, with the number of entries of the first section header, which is 0.
    let table = patched(&bytes, 32, &[1]);
    assert!(
        ElfFile::parse(&patched(&table, 56, &xnum))
            .unwrap()
            .segments()
            .is_empty()
    );
    let no_sections = patched(&patched(&table, 56, &xnum), 40, &[0; 8]);
    let message = "Missing ELF section headers for e_phnum overflow";
    assert_eq!(
        ElfFile::parse(&no_sections).unwrap_err().to_string(),
        message
    );
    let entry = patched(&patched(&table, 56, &[1]), 54, &[1]);
    let message = "Invalid ELF program header entry size";
    assert_eq!(ElfFile::parse(&entry).unwrap_err().to_string(), message);

    assert_eq!(error(58, &[1]), "Invalid ELF section header entry size");
    assert_eq!(
        error(40, &[0xff; 8]),
        "Invalid ELF section header offset or size"
    );
    assert_eq!(
        error(60, &[0xff; 2]),
        "Invalid ELF section header offset/size/alignment"
    );
    assert_eq!(error(62, &[0, 0]), "Invalid ELF e_shstrndx");
    assert_eq!(error(62, &[0x7f, 0]), "Invalid ELF e_shstrndx");
    // Without a table of sections the file has none, and a table of 0 sections is empty.
    let none = patched(&bytes, 40, &[0; 8]);
    assert!(ElfFile::parse(&none).unwrap().sections().is_empty());
    let empty = patched(&bytes, 60, &[0; 2]);
    assert!(ElfFile::parse(&empty).unwrap().sections().is_empty());
}
