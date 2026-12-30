//! What the linker refuses, with the file and the reason.

use rt_link::Options;
use rt_object::elf::{self, RelocationType};
use rt_object::write::SymbolSection;

use crate::fixture::{ARM, CODE, READ, TLS, Unit, WRITE, X86, error, start, try_link, words};

fn link_error(inputs: &[(&str, &[u8])]) -> String {
    let error = try_link(&Options::default(), inputs).expect_err("an error");
    error.to_string()
}

#[test]
fn files_that_are_not_inputs() {
    assert_eq!(link_error(&[]), "there is no object to link");
    assert!(link_error(&[("a.txt", b"text")]).starts_with("a.txt: "));
    let (unit, _) = start(X86, &[0xc3]);
    let mut file = unit.finish();
    file[16] = 2;
    assert_eq!(
        link_error(&[("a.o", &file)]),
        "a.o: it is neither an object nor a library"
    );
    file[18] = 243;
    assert_eq!(
        link_error(&[("a.o", &file)]),
        "a.o: it is for an unsupported machine"
    );
    let (other, _) = start(ARM, &words(&[0xd65f_03c0]));
    assert_eq!(
        error(&[&unit, &other]),
        "1.o: it is for another machine than the first input"
    );
}

#[test]
fn symbols_without_definition() {
    assert_eq!(error(&[&Unit::new(X86)]), "_start is not defined");
    let (mut unit, text) = start(X86, &[0; 8]);
    for (offset, name) in [(0, "two"), (4, "one")] {
        let symbol = unit.undefined(name);
        unit.relocate(text, offset, symbol, elf::R_X86_64_PC32, -4);
    }
    // All of them, in order.
    assert_eq!(
        error(&[&unit]),
        "0.o: one is not defined\n0.o: two is not defined"
    );
    // A use in what is left out does not count.
    let (program, _) = start(X86, &[0xc3]);
    let mut unused = Unit::new(X86);
    let text = unused.code(".text.unused", &[0; 4]);
    let missing = unused.undefined("missing");
    unused.relocate(text, 0, missing, elf::R_X86_64_PC32, -4);
    crate::fixture::link(&[&program, &unused]);
}

#[test]
fn symbols_with_two_definitions() {
    let (first, _) = start(X86, &[0xc3]);
    let (second, _) = start(X86, &[0xc3]);
    assert_eq!(
        error(&[&first, &second]),
        "1.o: _start is already defined in 0.o"
    );
}

/// `_start` that is not code, but a number.
#[test]
fn a_start_without_address() {
    let mut unit = Unit::new(X86);
    let kind = (elf::STB_GLOBAL, elf::STT_NOTYPE);
    unit.symbol("_start", kind, SymbolSection::Absolute, 7, 0);
    assert_eq!(error(&[&unit]), "_start is not defined");
}

/// The error of a relocation of a symbol in the code of the program.
fn relocation(section: (&str, elf::SectionFlags), r_type: RelocationType, addend: i64) -> String {
    let (mut unit, _) = start(X86, &[0xc3]);
    let flags = elf::SectionFlags(section.1.0 | elf::SHF_GNU_RETAIN.0);
    let place = unit.data(section.0, flags, &[0; 16]);
    let symbol = unit.undefined("_start");
    unit.relocate(place, 4, symbol, r_type, addend);
    error(&[&unit])
}

#[test]
fn relocations_that_cannot_be_written() {
    let fixed = |section| {
        format!("0.o: _start is used in {section} by code that is not position-independent")
    };
    // 32 bits of an address, and an address in memory that nobody can write.
    let text = (".text.x", CODE);
    assert_eq!(relocation(text, elf::R_X86_64_32S, 0), fixed(".text.x"));
    let read = (".rodata.x", READ);
    assert_eq!(relocation(read, elf::R_X86_64_64, 0), fixed(".rodata.x"));
    let data = (".data.x", WRITE);
    assert_eq!(relocation(data, elf::R_X86_64_32, 0), fixed(".data.x"));
    assert_eq!(
        relocation(data, elf::R_X86_64_GOTOFF64, 0),
        "0.o: the relocation 25 of .data.x is not supported"
    );
    let unknown = "0.o: _start is a thread variable used by an unknown sequence of code";
    for r_type in [
        elf::R_X86_64_TLSGD,
        elf::R_X86_64_TLSLD,
        elf::R_X86_64_GOTPC32_TLSDESC,
    ] {
        assert_eq!(relocation(text, r_type, 0), unknown);
    }
    assert_eq!(relocation(data, elf::R_X86_64_DTPOFF64, 0), unknown);
    let far = relocation(text, elf::R_X86_64_PC32, 1 << 40);
    let place = "0.o: .text.x+0x4: the use of _start: the value ";
    assert!(far.starts_with(place), "{far}");
}

#[test]
fn relocations_outside_their_section() {
    for (offset, r_type) in [
        (1, elf::R_X86_64_PC32),
        (100, elf::R_X86_64_PC32),
        (0, elf::R_X86_64_REX_GOTPCRELX),
        (2, elf::R_X86_64_REX_GOTPCRELX),
    ] {
        let (mut unit, text) = start(X86, &[0x8b; 4]);
        let symbol = unit.undefined("_start");
        unit.relocate(text, offset, symbol, r_type, 0);
        if offset == 0 {
            // It fits: it is an ordinary entry of the GOT.
            crate::fixture::link(&[&unit]);
        } else {
            let place = format!("0.o: .text._start+{offset:#x}: the use of _start: ");
            assert!(error(&[&unit]).starts_with(&place));
        }
    }
}

#[test]
fn sections_that_the_linker_does_not_know() {
    let program = |name: &str, flags| {
        let (mut unit, _) = start(X86, &[0xc3]);
        unit.data(name, flags, &[0; 8]);
        error(&[&unit])
    };
    let compressed = elf::SectionFlags(elf::SHF_COMPRESSED.0);
    assert_eq!(
        program(".debug_info", compressed),
        "0.o: the section .debug_info is compressed"
    );
    assert_eq!(
        program(".ctors", WRITE),
        "0.o: the section .ctors has constructors in the old format"
    );
    assert_eq!(
        program(".dtors.1", WRITE),
        "0.o: the section .dtors.1 has constructors in the old format"
    );
    let (mut unit, _) = start(X86, &[0xc3]);
    unit.space(".bss", WRITE, 8, 1 << 50);
    assert_eq!(error(&[&unit]), "0.o: the section .bss is too large");
    let (mut unit, _) = start(X86, &[0xc3]);
    let kind = (elf::STB_GLOBAL, elf::STT_OBJECT);
    unit.symbol("large", kind, SymbolSection::Common, 8, 1 << 50);
    assert_eq!(
        error(&[&unit]),
        "0.o: a symbol without a value is too large"
    );
    let (mut unit, _) = start(X86, &[0xc3]);
    unit.section(".rel.x", elf::SHT_REL, READ, 8, &[]);
    assert_eq!(
        error(&[&unit]),
        "0.o: relocations without addends are not supported"
    );
}

/// LLVM writes the profile of the calls for the linker in a section with `SHF_EXCLUDE`, whose relocations are `REL`.
#[test]
fn relocations_of_what_is_left_out() {
    const HEADER: usize = 64;
    let (mut unit, _) = start(X86, &[0xc3]);
    let excluded = elf::SectionFlags(elf::SHF_EXCLUDE.0);
    unit.section(".profile", elf::SHT_PROGBITS, excluded, 8, &[0; 8]);
    unit.section(".rel.profile", elf::SHT_REL, crate::fixture::NONE, 8, &[]);
    let mut file = unit.finish();
    let word = |file: &[u8], at: usize| {
        u32::from_le_bytes(file[at..at + 4].try_into().expect("four bytes"))
    };
    let table = word(&file, 0x28) as usize;
    let count = usize::from(file[0x3c]);
    let place = |index: usize| table + index * HEADER;
    let find = |wanted: &dyn Fn(usize) -> bool| {
        (0..count)
            .find(|index| wanted(place(*index)))
            .expect("the section")
    };
    let profile = find(&|at| u64::from(word(&file, at + 8)) == elf::SHF_EXCLUDE.0);
    let relocations = find(&|at| word(&file, at + 4) == elf::SHT_REL.0);
    let info = place(relocations) + 44;
    let index = u32::try_from(profile).expect("a small index");
    file[info..info + 4].copy_from_slice(&index.to_le_bytes());
    assert!(try_link(&Options::default(), &[("0.o", &file)]).is_ok());
}

/// A function that the program chooses when it starts needs a loader that the static executable does not have.
#[test]
fn indirect_functions() {
    let (mut unit, text) = start(X86, &[0; 8]);
    let kind = (elf::STB_GLOBAL, elf::STT_GNU_IFUNC);
    let chosen = unit.symbol("chosen", kind, SymbolSection::Section(text), 4, 4);
    unit.relocate(text, 0, chosen, elf::R_X86_64_PLT32, -4);
    assert_eq!(
        error(&[&unit]),
        "0.o: chosen is an indirect function, which is not supported"
    );
}

/// Every byte of an object changed to a value at the limits gives an error or an executable, never a panic.
#[test]
fn damaged_objects() {
    let (mut unit, text) = start(X86, &[0x48, 0x8b, 0x05, 0, 0, 0, 0, 0xe8, 0, 0, 0, 0]);
    let own = unit.undefined("_start");
    unit.relocate(text, 3, own, elf::R_X86_64_REX_GOTPCRELX, -4);
    unit.relocate(text, 8, own, elf::R_X86_64_PLT32, -4);
    let zeros = unit.space(".bss.x", WRITE, 8, 8);
    unit.define("zeros", zeros, 0);
    unit.section(".tdata", elf::SHT_PROGBITS, TLS, 4, &[1; 4]);
    let strings = elf::SectionFlags(READ.0 | elf::SHF_MERGE.0 | elf::SHF_STRINGS.0);
    let strings = unit.section(".rodata.s", elf::SHT_PROGBITS, strings, 1, b"a\0b\0");
    let group = unit.define("group", strings, 0);
    unit.comdat(group, &[strings]);
    let common = (elf::STB_GLOBAL, elf::STT_OBJECT);
    let common = unit.symbol("common", common, SymbolSection::Common, 8, 8);
    unit.relocate(text, 0, common, elf::R_X86_64_NONE, 0);
    crate::unwind::frames(&mut unit, &[own]);
    let good = unit.finish();
    for value in [0, 1, 0x7f, 0x80, 0xff] {
        for position in 0..good.len() {
            let mut damaged = good.clone();
            damaged[position] = value;
            let _ = try_link(&Options::default(), &[("a.o", &damaged)]);
        }
    }
    for len in 0..good.len() {
        let _ = try_link(&Options::default(), &[("a.o", &good[..len])]);
    }
}
