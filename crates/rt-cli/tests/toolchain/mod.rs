//! A toolchain of the test: a runtime that only has the names that the programs need.

use rt_object::elf::R_AARCH64_CALL26;
use rt_object::write::{Object, Relocation, StandardSection, Symbol, SymbolSection};
use rt_object::{Architecture, BinaryFormat, Endianness, RelocationFlags, SymbolFlags, SymbolKind, SymbolScope};
use rtc_llvm_sys::{Context, Llvm};

use crate::support::Project;

/// An object with `names`, all at the same place of its code, which refers to `needed`.
fn object(names: &[&str], needed: &[&str]) -> Vec<u8> {
    let mut object = Object::new(BinaryFormat::Elf, Architecture::Aarch64, Endianness::Little);
    let text = object.section_id(StandardSection::Text);
    object.append_section_data(text, &[0; 16], 16);
    let symbol = |name: &str, section: SymbolSection| Symbol {
        name: name.as_bytes().to_vec(),
        value: 0,
        size: 0,
        kind: SymbolKind::Text,
        scope: SymbolScope::Dynamic,
        weak: false,
        section,
        flags: SymbolFlags::None,
    };
    for name in names {
        object.add_symbol(symbol(name, SymbolSection::Section(text)));
    }
    for (name, offset) in needed.iter().zip((0..).step_by(4)) {
        let symbol = object.add_symbol(symbol(name, SymbolSection::Undefined));
        let flags = RelocationFlags::Elf { r_type: R_AARCH64_CALL26 };
        object.add_relocation(text, Relocation { offset, symbol, addend: 0, flags }).expect("a call");
    }
    object.write().expect("an object")
}

/// An archive with no member and its table of symbols.
pub fn empty_archive() -> Vec<u8> {
    format!("!<arch>\n{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n\0\0\0\0", "/", 0, 0, 0, 0, 4).into_bytes()
}

/// Installs a toolchain that builds for `linux-arm64` in the folder where [`Project::rt`] looks for one.
pub fn install(project: &Project) {
    let rt = std::fs::read(env!("CARGO_BIN_EXE_rt")).expect("rt");
    project.write("toolchain/bin/rt", &rt);
    let permissions = std::fs::metadata(env!("CARGO_BIN_EXE_rt")).expect("rt").permissions();
    std::fs::set_permissions(project.0.join("toolchain/bin/rt"), permissions).expect("a program");
    let musl = SYSROOT;
    runtime(project, &[], &[]);
    project.write(&format!("{musl}/crtn.o"), &object(&[], &[]));
    for archive in
        [&format!("{musl}/libunwind.a"), &format!("{musl}/libc.a"), "toolchain/lib/rt/linux-arm64-musl/librt_runtime.a"]
    {
        project.write(archive, &empty_archive());
    }
    // The names of the runtime are in `crti.o`, so its bitcode has none.
    let context = Context::new(Llvm::load().expect("LLVM"));
    let runtime = context.parse("runtime", "").expect("a module").bitcode();
    project.write("toolchain/lib/rt/linux-arm64-musl/librt_runtime.bc", &runtime);
}

/// Writes a runtime of the test that has `names` too, and whose start calls `program`.
pub fn runtime(project: &Project, names: &[&str], program: &[&str]) {
    let all: Vec<&str> = RUNTIME.iter().chain(names).copied().collect();
    project.write(&format!("{SYSROOT}/rcrt1.o"), &object(&["_start"], program));
    project.write(&format!("{SYSROOT}/crti.o"), &object(&all, &[]));
}

/// The folder of the C library.
const SYSROOT: &str = "toolchain/sysroot/musl-linux-arm64/lib";
/// What the program of the test calls.
const RUNTIME: &[&str] = &["rt_preempt_yield", "rt_need_preempt"];
