//! Static executables of both machines.

use rt_link::Options;
use rt_object::Architecture;
use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::write::{SectionId, SymbolSection};

use crate::fixture::{ARM, READ, Unit, WRITE, X86, link, start, try_link, words};
use crate::image::Image;

/// A program that calls a function, reads a string and takes a pointer to data from the GOT.
fn x86() -> Unit {
    let (mut unit, text) = start(
        X86,
        &[
            0xe8, 0, 0, 0, 0, // call helper
            0x48, 0x8d, 0x3d, 0, 0, 0, 0, // lea message(%rip), %rdi
            0x48, 0x8b, 0x05, 0, 0, 0, 0, // mov table@GOTPCREL(%rip), %rax
            0x48, 0x39, 0x05, 0, 0, 0, 0, // cmp %rax, table@GOTPCREL(%rip)
            0x0f, 0x0b,
        ],
    );
    let (helper, message, table) = (
        unit.undefined("helper"),
        unit.undefined("message"),
        unit.undefined("table"),
    );
    unit.relocate(text, 1, helper, elf::R_X86_64_PLT32, -4);
    unit.relocate(text, 8, message, elf::R_X86_64_PC32, -4);
    unit.relocate(text, 15, table, elf::R_X86_64_REX_GOTPCRELX, -4);
    unit.relocate(text, 22, table, elf::R_X86_64_GOTPCREL, -4);
    unit
}

fn arm() -> Unit {
    let code = [
        0x9400_0000, // bl helper
        0x9000_0000, // adrp x0, message
        0x9100_0000, // add x0, x0, :lo12:message
        0x9000_0001, // adrp x1, :got:table
        0xf940_0021, // ldr x1, [x1, :got_lo12:table]
        0xd65f_03c0, // ret
    ];
    let (mut unit, text) = start(ARM, &words(&code));
    let (helper, message, table) = (
        unit.undefined("helper"),
        unit.undefined("message"),
        unit.undefined("table"),
    );
    unit.relocate(text, 0, helper, elf::R_AARCH64_CALL26, 0);
    unit.relocate(text, 4, message, elf::R_AARCH64_ADR_PREL_PG_HI21, 0);
    unit.relocate(text, 8, message, elf::R_AARCH64_ADD_ABS_LO12_NC, 0);
    unit.relocate(text, 12, table, elf::R_AARCH64_ADR_GOT_PAGE, 0);
    unit.relocate(text, 16, table, elf::R_AARCH64_LD64_GOT_LO12_NC, 0);
    unit
}

/// The definitions of the programs, a function that nobody calls and what only it uses.
fn definitions(architecture: Architecture, absolute: elf::RelocationType) -> Unit {
    let mut unit = Unit::new(architecture);
    let helper = unit.code(".text.helper", &[0; 8]);
    unit.define("helper", helper, 0);
    let unused = unit.code(".text.unused", &[0; 8]);
    unit.define("unused", unused, 0);
    let hidden = unit.data(".rodata.hidden", READ, b"hidden");
    let hidden = unit.define("hidden", hidden, 0);
    unit.relocate(unused, 0, hidden, elf::R_X86_64_PC32, 0);
    let message = unit.data(".rodata.message", READ, b"hello");
    unit.define("message", message, 0);
    let table = unit.data(".data.rel.ro.table", WRITE, &[0; 16]);
    unit.define("table", table, 0);
    let count = unit.data(".data.count", WRITE, &7u64.to_le_bytes());
    let count = unit.define("count", count, 0);
    let zeros = unit.space(".bss.zeros", WRITE, 32, 100);
    let zeros = unit.define("zeros", zeros, 0);
    unit.relocate(table, 0, count, absolute, 0);
    unit.relocate(table, 8, zeros, absolute, 4);
    unit
}

/// What the two programs have in common.
fn check(image: &Image, relative: elf::RelocationType) {
    assert_eq!(image.entry(), image.symbol("_start"));
    assert_eq!(image.memory(image.symbol("message"), 5), b"hello");
    assert_eq!(image.long(image.symbol("count")), 7);
    assert_eq!(image.symbol("zeros") % 32, 0);
    assert_eq!(
        image.relocated(image.symbol("table")),
        image.symbol("count")
    );
    assert_eq!(
        image.relocated(image.symbol("table") + 8),
        image.symbol("zeros") + 4
    );
    for missing in ["unused", "hidden"] {
        assert_eq!(image.try_symbol(missing), None);
    }
    assert!(!image.0.windows(6).any(|bytes| bytes == b"hidden"));
    let relocations = image.relocations();
    assert!(relocations.iter().all(|rela| rela.r_type == relative));
    assert!(relocations.is_sorted_by_key(|rela| rela.place));
    // A static executable: neither a loader nor libraries.
    assert!(image.segments(elf::PT_INTERP).is_empty());
    assert_eq!(image.tag(elf::DT_NEEDED), None);
    assert_eq!(image.tag(elf::DT_SYMTAB), None);
    assert_eq!(image.tag(elf::DT_RELA), Some(image.address(".rela.dyn")));
    assert_eq!(
        image.tag(elf::DT_RELASZ),
        Some(24 * relocations.len() as u64)
    );
    assert_eq!(image.dynamic().last(), Some(&(elf::DT_NULL, 0)));
}

#[test]
fn a_static_program_of_x86_64() {
    let image = link(&[&x86(), &definitions(X86, elf::R_X86_64_64)]);
    check(&image, elf::R_X86_64_RELATIVE);
    let start = image.entry();
    assert_eq!(image.target(start + 1), image.symbol("helper"));
    assert_eq!(image.target(start + 8), image.symbol("message"));
    // The first load from the GOT becomes a `lea`; the second instruction has no such form.
    assert_eq!(image.memory(start + 12, 3), [0x48, 0x8d, 0x05]);
    assert_eq!(image.target(start + 15), image.symbol("table"));
    let entry = image.target(start + 22);
    assert_eq!(entry, image.address(".got"));
    assert_eq!(image.relocated(entry), image.symbol("table"));
    // Between two functions there are traps.
    assert_eq!(image.memory(start + 28, 4), [0xcc; 4]);
}

#[test]
fn a_static_program_of_aarch64() {
    let image = link(&[&arm(), &definitions(ARM, elf::R_AARCH64_ABS64)]);
    check(&image, elf::R_AARCH64_RELATIVE);
    let start = image.entry();
    assert_eq!(image.branch(start), image.symbol("helper"));
    let message = image.page(start + 4) + image.low(start + 8);
    assert_eq!(message, image.symbol("message"));
    let entry = image.page(start + 12) + image.low(start + 16) * 8;
    assert_eq!(entry, image.address(".got"));
    assert_eq!(image.relocated(entry), image.symbol("table"));
}

#[test]
fn the_same_inputs_give_the_same_bytes() {
    let units = [x86(), definitions(X86, elf::R_X86_64_64)];
    let first = link(&[&units[0], &units[1]]);
    let second = link(&[&units[0], &units[1]]);
    assert_eq!(first.0, second.0);
}

#[test]
fn build_ids_and_notes() {
    let (mut unit, _) = start(X86, &[0xc3]);
    let note = [4u32, 4, 9, 0x5452, 42].map(u32::to_le_bytes).concat();
    unit.section(".note.app", elf::SHT_NOTE, READ, 4, &note);
    let options = Options {
        build_id: b"abcde",
        ..Options::default()
    };
    let output = try_link(&options, &[("a.o", &unit.finish())]).expect("a link");
    let image = Image::new(output.executable);
    let id = image.contents(".note.gnu.build-id");
    assert_eq!(id, b"\x04\0\0\0\x05\0\0\0\x03\0\0\0GNU\0abcde\0\0\0");
    assert_eq!(image.contents(".note.app"), note);
    let segment = image.segment(elf::PT_NOTE);
    assert_eq!(segment.p_filesz.get(LE), (id.len() + note.len()) as u64);
}

#[test]
fn a_program_without_relocations() {
    let (unit, _) = start(X86, &[0xc3]);
    let image = link(&[&unit]);
    assert!(image.relocations().is_empty());
    assert_eq!(image.tag(elf::DT_RELA), None);
    assert!(image.find(".eh_frame_hdr").is_none());
    assert!(image.segments(elf::PT_NOTE).is_empty());
    assert_eq!(image.segments(elf::PT_LOAD).len(), 3);
}

fn array(unit: &mut Unit, name: &str, sh_type: elf::SectionType, function: &str) -> SectionId {
    let text = unit.code(&format!(".text.{function}"), &[0xc3]);
    let symbol = unit.define(function, text, 0);
    let section = unit.section(name, sh_type, WRITE, 8, &[0; 8]);
    unit.relocate(section, 0, symbol, elf::R_X86_64_64, 0);
    section
}

/// The functions of the start and of the end stay without anything that calls them, in the order of their number.
#[test]
fn functions_of_the_start() {
    let (mut unit, text) = start(X86, &[0; 32]);
    for (offset, limit) in [
        (0, "__init_array_start"),
        (4, "__init_array_end"),
        (8, "__fini_array_start"),
        (12, "__fini_array_end"),
        (16, "__preinit_array_start"),
        (20, "__preinit_array_end"),
    ] {
        let limit = unit.undefined(limit);
        unit.relocate(text, offset, limit, elf::R_X86_64_PC32, -4);
    }
    let init = elf::SHT_INIT_ARRAY;
    array(&mut unit, ".init_array", init, "last");
    array(&mut unit, ".init_array.200", init, "second");
    array(&mut unit, ".init_array.00100", init, "first");
    array(&mut unit, ".fini_array", elf::SHT_FINI_ARRAY, "end");
    for (name, code) in [(".init", 0x50), (".fini", 0x58)] {
        unit.section(name, elf::SHT_PROGBITS, crate::fixture::CODE, 4, &[code]);
        unit.section(name, elf::SHT_PROGBITS, crate::fixture::CODE, 4, &[0xc3]);
    }
    let image = link(&[&unit]);
    let start = image.entry();
    let init = image.target(start);
    let order = [0, 8, 16].map(|offset| image.relocated(init + offset));
    assert_eq!(
        order,
        ["first", "second", "last"].map(|name| image.symbol(name))
    );
    assert_eq!(image.target(start + 4), init + 24);
    assert_eq!(
        image.relocated(image.target(start + 8)),
        image.symbol("end")
    );
    assert_eq!(image.target(start + 12), image.target(start + 8) + 8);
    // An array that does not exist has no entries.
    assert_eq!([16, 20].map(|offset| image.target(start + offset)), [0, 0]);
    // The parts of .init are one function: between them nothing happens.
    assert_eq!(image.contents(".init"), [0x50, 0x90, 0x90, 0x90, 0xc3]);
    assert_eq!(image.contents(".fini"), [0x58, 0x90, 0x90, 0x90, 0xc3]);
}

/// The names that the linker defines.
#[test]
fn limits_of_the_program() {
    let names = [
        "__ehdr_start",
        "__dso_handle",
        "_etext",
        "_edata",
        "_end",
        "_DYNAMIC",
        "_GLOBAL_OFFSET_TABLE_",
        "__GNU_EH_FRAME_HDR",
        "__start_app_table",
        "__stop_app_table",
    ];
    let (mut unit, text) = start(X86, &[0; 64]);
    for (name, offset) in names.into_iter().zip((0..).step_by(4)) {
        let symbol = unit.undefined(name);
        unit.relocate(text, offset, symbol, elf::R_X86_64_PC32, -4);
    }
    for value in [1, 2] {
        unit.data("app_table", READ, &[value; 8]);
    }
    unit.space(
        ".bss",
        elf::SectionFlags(WRITE.0 | elf::SHF_GNU_RETAIN.0),
        8,
        24,
    );
    unit.data(
        ".data",
        elf::SectionFlags(WRITE.0 | elf::SHF_GNU_RETAIN.0),
        &[1; 3],
    );
    let image = link(&[&unit]);
    let targets: Vec<_> = names
        .iter()
        .zip((0..).step_by(4))
        .map(|(_, offset)| image.target(image.entry() + offset))
        .collect();
    let table = image.address("app_table");
    assert_eq!(
        targets,
        [
            0,
            0,
            image.entry() + 64,
            image.address(".data") + 3,
            image.address(".bss") + 24,
            image.address(".dynamic"),
            image.address(".got"),
            0,
            table,
            table + 16,
        ]
    );
    assert_eq!(image.memory(table, 16)[7..9], [1, 2]);
}

/// A name of the linker is the one of the program when the program defines it.
#[test]
fn a_program_with_its_own_end() {
    let (mut unit, text) = start(X86, &[0; 8]);
    let end = unit.define("end", text, 6);
    unit.relocate(text, 0, end, elf::R_X86_64_PC32, -4);
    let image = link(&[&unit]);
    assert_eq!(image.target(image.entry()), image.entry() + 6);
}

/// The strings and the constants that are repeated are written once, also from the section symbol plus an offset.
#[test]
fn repeated_constants() {
    let strings = elf::SectionFlags(READ.0 | elf::SHF_MERGE.0 | elf::SHF_STRINGS.0);
    let (mut unit, text) = start(X86, &[0; 16]);
    let bits = elf::SHT_PROGBITS;
    let section = unit.section(".rodata.str1.1", bits, strings, 1, b"one\0two\0");
    let own = unit.0.section_symbol(section);
    let other = unit.undefined("other");
    unit.relocate(text, 0, own, elf::R_X86_64_PC32, 4 - 4);
    unit.relocate(text, 4, other, elf::R_X86_64_PC32, 1 - 4);
    let mut second = Unit::new(X86);
    let section = second.section(".rodata.str1.1", bits, strings, 1, b"zero\0two\0");
    second.define("other", section, 5);
    let image = link(&[&unit, &second]);
    let two = image.target(image.entry());
    assert_eq!(image.memory(two, 4), b"two\0");
    assert_eq!(image.symbol("other"), two);
    assert_eq!(image.target(image.entry() + 4), two + 1);
    let rodata = image.contents(".rodata");
    let count = rodata.windows(4).filter(|part| *part == b"two\0").count();
    assert_eq!(count, 1);
}

/// Variables without a value that several objects declare: the largest one counts, and a definition wins.
#[test]
fn common_symbols() {
    let kind = (elf::STB_GLOBAL, elf::STT_OBJECT);
    let mut units = Vec::new();
    for (align, size) in [(4, 40), (64, 8)] {
        let (mut unit, text) = if units.is_empty() {
            start(X86, &[0; 16])
        } else {
            let mut unit = Unit::new(X86);
            let text = unit.code(".text.other", &[0; 8]);
            (unit, text)
        };
        let shared = unit.symbol("shared", kind, SymbolSection::Common, align, size);
        let defined = unit.symbol("defined", kind, SymbolSection::Common, 4, 4);
        unit.relocate(text, 0, shared, elf::R_X86_64_PC32, -4);
        unit.relocate(text, 4, defined, elf::R_X86_64_PC32, -4);
        units.push(unit);
    }
    let data = units[1].data(".data.x", WRITE, &[9; 4]);
    let mut third = Unit::new(X86);
    let data_of_third = third.data(".data.defined", WRITE, &[8; 4]);
    third.define("defined", data_of_third, 0);
    let _ = data;
    let image = link(&[&units[0], &units[1], &third]);
    let bss = image.section(".bss");
    assert_eq!(bss.sh_addralign.get(LE), 64);
    assert_eq!(bss.sh_size.get(LE), 40);
    assert_eq!(image.target(image.entry()), bss.sh_addr.get(LE));
    assert_eq!(image.memory(image.target(image.entry() + 4), 4), [8; 4]);
}

/// Of a repeated group only the first copy stays, and a weak definition gives way.
#[test]
fn repeated_definitions() {
    let group = |code: u8| {
        let mut unit = Unit::new(X86);
        let text = unit.code(".text.shared", &[code; 4]);
        let symbol = unit.define("shared", text, 0);
        unit.comdat(symbol, &[text]);
        let weak = unit.code(".text.weak", &[code + 0x10; 4]);
        let kind = (elf::STB_WEAK, elf::STT_FUNC);
        unit.symbol("weak", kind, SymbolSection::Section(weak), 0, 4);
        unit
    };
    let (mut unit, text) = start(X86, &[0; 8]);
    for (offset, name) in [(0, "shared"), (4, "weak")] {
        let symbol = unit.undefined(name);
        unit.relocate(text, offset, symbol, elf::R_X86_64_PC32, -4);
    }
    let mut strong = Unit::new(X86);
    let code = strong.code(".text.strong", &[0x33; 4]);
    strong.define("weak", code, 0);
    let image = link(&[&unit, &group(1), &group(2), &strong]);
    assert_eq!(image.memory(image.target(image.entry()), 4), [1; 4]);
    assert_eq!(image.memory(image.target(image.entry() + 4), 4), [0x33; 4]);
    let image = link(&[&unit, &group(1), &group(2)]);
    assert_eq!(image.memory(image.target(image.entry() + 4), 4), [0x11; 4]);
}

/// A weak symbol without definition is 0 in data and in the GOT, and on AArch64 a call to it goes on.
#[test]
fn weak_symbols_without_definition() {
    let (mut unit, text) = start(
        X86,
        &[0x48, 0x8b, 0x05, 0, 0, 0, 0, 0x48, 0x39, 0x05, 0, 0, 0, 0],
    );
    let weak = unit.weak("missing");
    unit.relocate(text, 3, weak, elf::R_X86_64_REX_GOTPCRELX, -4);
    unit.relocate(text, 10, weak, elf::R_X86_64_GOTPCREL, -4);
    let data = unit.data(".data", WRITE, &[1; 8]);
    unit.define("data", data, 0);
    unit.relocate(data, 0, weak, elf::R_X86_64_64, 0);
    let user = unit.undefined("data");
    let other = unit.code(".init", &[0; 4]);
    unit.relocate(other, 0, user, elf::R_X86_64_PC32, -4);
    let image = link(&[&unit]);
    assert!(image.relocations().is_empty());
    assert_eq!(image.long(image.symbol("data")), 0);
    // mov $0, %rax
    assert_eq!(
        image.memory(image.entry(), 7),
        [0x48, 0xc7, 0xc0, 0, 0, 0, 0]
    );
    assert_eq!(image.long(image.target(image.entry() + 10)), 0);

    let (mut unit, text) = start(ARM, &words(&[0x9400_0000, 0x9000_0000]));
    let weak = unit.weak("missing");
    unit.relocate(text, 0, weak, elf::R_AARCH64_CALL26, 0);
    unit.relocate(text, 4, weak, elf::R_AARCH64_ADR_PREL_PG_HI21, 0);
    let image = link(&[&unit]);
    assert_eq!(image.branch(image.entry()), image.entry() + 4);
    assert_eq!(image.page(image.entry() + 4), image.entry() & !0xfff);
}

/// Absolute symbols do not move with the program, and the size of a symbol is a value too.
#[test]
fn values_that_are_not_addresses() {
    let (mut unit, text) = start(X86, &[0; 16]);
    let kind = (elf::STB_GLOBAL, elf::STT_NOTYPE);
    let value = unit.symbol("value", kind, SymbolSection::Absolute, 0x1234, 0);
    let sized = unit.symbol("sized", kind, SymbolSection::Section(text), 0, 16);
    unit.relocate(text, 0, value, elf::R_X86_64_32, 1);
    unit.relocate(text, 4, sized, elf::R_X86_64_SIZE32, 2);
    unit.relocate(text, 8, value, elf::R_X86_64_NONE, 0);
    let image = link(&[&unit]);
    assert_eq!(image.word(image.entry()), 0x1235);
    assert_eq!(image.word(image.entry() + 4), 18);
    assert!(image.relocations().is_empty());
}

/// The zeros that the program writes only when it starts take their space in the segment that becomes read-only.
#[test]
fn zeros_in_relocated_data() {
    let (mut unit, text) = start(X86, &[0; 8]);
    let zeros = unit.space(".bss.rel.ro.x", WRITE, 16, 40);
    let zeros = unit.define("zeros", zeros, 0);
    unit.relocate(text, 0, zeros, elf::R_X86_64_PC32, -4);
    let image = link(&[&unit]);
    let section = image.section(".data.rel.ro");
    assert_eq!(section.sh_type.get(LE), elf::SHT_PROGBITS);
    assert_eq!(image.contents(".data.rel.ro"), [0; 40]);
}

/// The sections of the program with their own names keep them, and `SHF_GNU_RETAIN` keeps what nothing uses.
#[test]
fn sections_with_their_own_names() {
    let (mut unit, _) = start(X86, &[0xc3]);
    unit.data(".rt_lost", READ, b"lost");
    let kept = elf::SectionFlags(READ.0 | elf::SHF_GNU_RETAIN.0);
    unit.data(".rt_assets", kept, b"assets");
    let unwind = elf::SHT_X86_64_UNWIND;
    unit.section(".app_unwind", unwind, kept, 8, b"unwind");
    let excluded = elf::SectionFlags(kept.0 | elf::SHF_EXCLUDE.0);
    unit.data(".excluded", excluded, b"excluded");
    unit.data(".note.GNU-stack", crate::fixture::NONE, b"");
    let image = link(&[&unit]);
    assert_eq!(image.contents(".rt_assets"), b"assets");
    let section = image.section(".app_unwind");
    assert_eq!(section.sh_type.get(LE), elf::SHT_PROGBITS);
    let sections = image.sections();
    for missing in [".rt_lost", ".excluded", ".note.GNU-stack"] {
        assert!(!sections.iter().any(|name| name == missing));
    }
}
