//! A small program of two objects, and what its executable holds.

use std::path::PathBuf;

use rt_names::{LINUX_X64, Target};
use rt_object::read::elf::ElfFile;
use rt_object::write::{Object, Relocation, SectionId, SectionKind, StandardSection, Symbol, SymbolSection};
use rt_object::{Architecture, BinaryFormat, Endianness, RelocationFlags, SymbolFlags, SymbolKind, SymbolScope, elf};
use rtc_link::inputs::{Input, Kind, Libc, Reason, SECTIONS};
use rtc_link::manifest::{Backend, Manifest, Mode};

use super::Folder;

pub fn manifest(target: Target, libc: Libc) -> Manifest {
    Manifest {
        name: "hello".to_owned(),
        version: "1.2.0".to_owned(),
        rt: "0.1.0".to_owned(),
        abi: 1,
        target,
        libc,
        mode: Mode::Development,
        backend: Backend::Cranelift,
        source_date: None,
        lock: None,
        features: Vec::new(),
        functions: Vec::new(),
    }
}

fn object(target: Target) -> Object<'static> {
    let architecture = if target == LINUX_X64 { Architecture::X86_64 } else { Architecture::Aarch64 };
    Object::new(BinaryFormat::Elf, architecture, Endianness::Little)
}

fn define(object: &mut Object<'_>, name: &str, section: SectionId) {
    object.add_symbol(Symbol {
        name: name.as_bytes().to_vec(),
        value: 0,
        size: 0,
        kind: SymbolKind::Text,
        scope: SymbolScope::Dynamic,
        weak: false,
        section: SymbolSection::Section(section),
        flags: SymbolFlags::None,
    });
}

/// An object whose `_start` holds the address of `greeting`, with a line table and debugging information.
pub fn start(target: Target) -> Vec<u8> {
    let mut object = object(target);
    let text = object.section_id(StandardSection::Text);
    object.append_section_data(text, &[0; 16], 16);
    define(&mut object, "_start", text);
    let data = object.section_id(StandardSection::Data);
    object.append_section_data(data, &[0; 8], 8);
    define(&mut object, "table", data);
    let greeting = object.add_symbol(Symbol {
        name: b"greeting".to_vec(),
        value: 0,
        size: 0,
        kind: SymbolKind::Unknown,
        scope: SymbolScope::Unknown,
        weak: false,
        section: SymbolSection::Undefined,
        flags: SymbolFlags::None,
    });
    let r_type = if target == LINUX_X64 { elf::R_X86_64_PC32 } else { elf::R_AARCH64_PREL32 };
    let flags = RelocationFlags::Elf { r_type };
    object.add_relocation(text, Relocation { offset: 8, symbol: greeting, addend: 0, flags }).expect("a relocation");
    for (name, kind) in [(".rt_lines", SectionKind::ReadOnlyData), (".debug_info", SectionKind::Debug)] {
        let section = object.add_section(Vec::new(), name.as_bytes().to_vec(), kind);
        object.append_section_data(section, name.as_bytes(), 1);
        if kind == SectionKind::ReadOnlyData {
            let sh_flags = elf::SectionFlags(elf::SHF_ALLOC.0 | elf::SHF_GNU_RETAIN.0);
            *object.section_flags_mut(section) = rt_object::SectionFlags::Elf { sh_type: elf::SHT_PROGBITS, sh_flags };
        }
    }
    object.write().expect("an object")
}

/// An object with `greeting`.
pub fn greeting(target: Target, text: &str) -> Vec<u8> {
    let mut object = object(target);
    let section = object.section_id(StandardSection::ReadOnlyData);
    object.append_section_data(section, text.as_bytes(), 1);
    define(&mut object, "greeting", section);
    object.write().expect("an object")
}

/// The program in a folder: its two objects and the one of the sections.
pub fn inputs(folder: &Folder, target: Target) -> Vec<Input> {
    vec![
        input(folder.write("start.o", &start(target)), Reason::Startup),
        input(folder.write("greeting.o", &greeting(target, "hello")), Reason::Application),
        input(SECTIONS.into(), Reason::Sections),
    ]
}

pub fn input(path: PathBuf, reason: Reason) -> Input {
    Input { path, kind: Kind::Object, reason }
}

/// The contents of a section of an executable.
pub fn section(executable: &[u8], name: &str) -> Option<Vec<u8>> {
    let file = ElfFile::parse(executable).expect("an ELF file");
    let (_, section) = file.sections().section_by_name(name.as_bytes())?;
    Some(section.data(executable).expect("the contents").to_vec())
}
