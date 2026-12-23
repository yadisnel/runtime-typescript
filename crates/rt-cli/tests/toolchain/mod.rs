//! A toolchain of the test: a runtime that only has the names that the programs need.

use rt_object::write::{Object, StandardSection, Symbol, SymbolSection};
use rt_object::{Architecture, BinaryFormat, Endianness, SymbolFlags, SymbolKind, SymbolScope};

use crate::support::Project;

/// An object with `names`, all at the same place of its code.
fn object(names: &[&str]) -> Vec<u8> {
    let mut object = Object::new(BinaryFormat::Elf, Architecture::Aarch64, Endianness::Little);
    let text = object.section_id(StandardSection::Text);
    object.append_section_data(text, &[0; 16], 16);
    for name in names {
        object.add_symbol(Symbol {
            name: name.as_bytes().to_vec(),
            value: 0,
            size: 0,
            kind: SymbolKind::Text,
            scope: SymbolScope::Dynamic,
            weak: false,
            section: SymbolSection::Section(text),
            flags: SymbolFlags::None,
        });
    }
    object.write().expect("an object")
}

/// An archive with no member and its table of symbols.
fn empty_archive() -> Vec<u8> {
    format!("!<arch>\n{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n\0\0\0\0", "/", 0, 0, 0, 0, 4).into_bytes()
}

/// Installs a toolchain that builds for `linux-arm64` in the folder where [`Project::rt`] looks for one.
pub fn install(project: &Project) {
    let rt = std::fs::read(env!("CARGO_BIN_EXE_rt")).expect("rt");
    project.write("toolchain/bin/rt", &rt);
    let permissions = std::fs::metadata(env!("CARGO_BIN_EXE_rt")).expect("rt").permissions();
    std::fs::set_permissions(project.0.join("toolchain/bin/rt"), permissions).expect("a program");
    let musl = "toolchain/sysroot/musl-linux-arm64/lib";
    project.write(&format!("{musl}/rcrt1.o"), &object(&["_start"]));
    project.write(&format!("{musl}/crti.o"), &object(RUNTIME));
    project.write(&format!("{musl}/crtn.o"), &object(&[]));
    for archive in
        [&format!("{musl}/libunwind.a"), &format!("{musl}/libc.a"), "toolchain/lib/rt/linux-arm64-musl/librt_runtime.a"]
    {
        project.write(archive, &empty_archive());
    }
}

/// What the program of the test calls.
const RUNTIME: &[&str] = &["rt_preempt_yield", "rt_need_preempt"];
