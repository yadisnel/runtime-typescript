//! Thread variables: a static executable takes them from the thread pointer without calls.

use rt_object::Architecture;
use rt_object::LittleEndian as LE;
use rt_object::elf::{self, RelocationType};
use rt_object::write::SymbolSection;

use crate::fixture::{ARM, TLS, Unit, X86, link, start, words};
use crate::image::Image;

/// 12 bytes with a value and 20 without, aligned to 32: `first` is at 8 and `second` at 32 + 4.
fn variables(architecture: Architecture) -> Unit {
    let mut unit = Unit::new(architecture);
    let kind = (elf::STB_GLOBAL, elf::STT_TLS);
    // They stay although nothing uses them.
    let flags = elf::SectionFlags(TLS.0 | elf::SHF_GNU_RETAIN.0);
    let data = unit.section(".tdata.first", elf::SHT_PROGBITS, flags, 4, &[3; 12]);
    unit.symbol("first", kind, SymbolSection::Section(data), 8, 4);
    let zeros = unit.space(".tbss.second", flags, 32, 20);
    unit.symbol("second", kind, SymbolSection::Section(zeros), 4, 4);
    unit
}

fn check(image: &Image) {
    let segment = image.segment(elf::PT_TLS);
    assert_eq!(segment.p_filesz.get(LE), 12);
    assert_eq!(segment.p_memsz.get(LE), 32 + 20);
    assert_eq!(segment.p_align.get(LE), 32);
    assert_eq!(segment.p_vaddr.get(LE) % 32, 0);
    assert_eq!(image.memory(segment.p_vaddr.get(LE), 12), [3; 12]);
    // In the table of symbols they are offsets.
    assert_eq!(image.symbol("first"), 8);
    assert_eq!(image.symbol("second"), 36);
    assert!(image.relocations().is_empty());
}

/// A program of x86-64 with one relocation, or two, of a thread variable.
fn x86(code: &[u8], relocations: &[(u64, &str, RelocationType, i64)]) -> Image {
    let (mut unit, text) = start(X86, code);
    for &(offset, name, r_type, addend) in relocations {
        let symbol = unit.undefined(name);
        unit.relocate(text, offset, symbol, r_type, addend);
    }
    let image = link(&[&unit, &variables(X86)]);
    check(&image);
    image
}

/// The storage takes 52 bytes, 64 with its alignment, and ends at the thread pointer.
const FIRST: i32 = 8 - 64;
const SECOND: i32 = 36 - 64;

#[test]
fn local_exec_of_x86_64() {
    let code = [0x64, 0x8b, 0x04, 0x25, 0, 0, 0, 0];
    let image = x86(&code, &[(4, "second", elf::R_X86_64_TPOFF32, 0)]);
    assert_eq!(image.word(image.entry() + 4).cast_signed(), SECOND);
}

#[test]
fn initial_exec_of_x86_64() {
    let load = [0x48, 0x8b, 0x05, 0, 0, 0, 0];
    let relocations = [(3, "first", elf::R_X86_64_GOTTPOFF, -4)];
    let image = x86(&load, &relocations);
    // mov $first, %rax
    assert_eq!(image.memory(image.entry(), 3), [0x48, 0xc7, 0xc0]);
    assert_eq!(image.word(image.entry() + 3).cast_signed(), FIRST);

    // An instruction without that form reads the offset from the GOT, which nothing has to complete.
    let compare = [0x48, 0x39, 0x05, 0, 0, 0, 0];
    let image = x86(&compare, &relocations);
    let entry = image.target(image.entry() + 3);
    assert_eq!(image.long(entry).cast_signed(), i64::from(FIRST));
}

#[test]
fn general_dynamic_of_x86_64() {
    let code = [
        0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0, // data16 lea first@TLSGD(%rip), %rdi
        0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0, // data16 data16 rex.W call __tls_get_addr
    ];
    let image = x86(
        &code,
        &[
            (4, "first", elf::R_X86_64_TLSGD, -4),
            (12, "__tls_get_addr", elf::R_X86_64_PLT32, -4),
        ],
    );
    let start = image.entry();
    assert_eq!(
        image.memory(start, 12),
        [0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, 0x48, 0x8d, 0x80]
    );
    assert_eq!(image.word(start + 12).cast_signed(), FIRST);
}

#[test]
fn local_dynamic_of_x86_64() {
    let code = [
        0x48, 0x8d, 0x3d, 0, 0, 0, 0, // lea first@TLSLD(%rip), %rdi
        0xe8, 0, 0, 0, 0, // call __tls_get_addr
        0x8b, 0x80, 0, 0, 0, 0, // mov second@DTPOFF(%rax), %eax
    ];
    let image = x86(
        &code,
        &[
            (3, "first", elf::R_X86_64_TLSLD, -4),
            (8, "__tls_get_addr", elf::R_X86_64_PLT32, -4),
            (14, "second", elf::R_X86_64_DTPOFF32, 0),
        ],
    );
    let start = image.entry();
    assert_eq!(
        image.memory(start, 12),
        [0x66, 0x66, 0x66, 0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0]
    );
    assert_eq!(image.word(start + 14).cast_signed(), SECOND);
}

#[test]
fn descriptors_of_x86_64() {
    let code = [
        0x48, 0x8d, 0x05, 0, 0, 0, 0, // lea second@TLSDESC(%rip), %rax
        0xff, 0x10, // call *(%rax)
    ];
    let image = x86(
        &code,
        &[
            (3, "second", elf::R_X86_64_GOTPC32_TLSDESC, -4),
            (7, "second", elf::R_X86_64_TLSDESC_CALL, 0),
        ],
    );
    let start = image.entry();
    assert_eq!(image.memory(start, 3), [0x48, 0xc7, 0xc0]);
    assert_eq!(image.word(start + 3).cast_signed(), SECOND);
    assert_eq!(image.memory(start + 7, 2), [0x66, 0x90]);
}

/// On AArch64 the storage follows the two words of the thread pointer, with its alignment: it starts at 32.
#[test]
fn thread_variables_of_aarch64() {
    let code = [
        0x9000_0000, // adrp x0, :tlsdesc:second
        0xf940_0001, // ldr x1, [x0, :tlsdesc_lo12:second]
        0x9100_0000, // add x0, x0, :tlsdesc_lo12:second
        0xd63f_0020, // blr x1
        0x9000_0002, // adrp x2, :gottprel:first
        0xf940_0042, // ldr x2, [x2, :gottprel_lo12:first]
        0x9140_0000, // add x0, x0, :tprel_hi12:second
        0x9100_0000, // add x0, x0, :tprel_lo12:second
    ];
    let (mut unit, text) = start(ARM, &words(&code));
    let (first, second) = (unit.undefined("first"), unit.undefined("second"));
    for (offset, symbol, r_type) in [
        (0, second, elf::R_AARCH64_TLSDESC_ADR_PAGE21),
        (4, second, elf::R_AARCH64_TLSDESC_LD64_LO12),
        (8, second, elf::R_AARCH64_TLSDESC_ADD_LO12),
        (12, second, elf::R_AARCH64_TLSDESC_CALL),
        (16, first, elf::R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21),
        (20, first, elf::R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC),
        (24, second, elf::R_AARCH64_TLSLE_ADD_TPREL_HI12),
        (28, second, elf::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC),
    ] {
        unit.relocate(text, offset, symbol, r_type, 0);
    }
    let image = link(&[&unit, &variables(ARM)]);
    check(&image);
    let (first, second) = (32 + 8, 32 + 36);
    let start = image.entry();
    let code: Vec<_> = (0..8).map(|index| image.word(start + 4 * index)).collect();
    assert_eq!(
        code,
        [
            0xd503_201f,                // nop
            0xd503_201f,                // nop
            0xd2a0_0000,                // movz x0, #0, lsl #16
            0xf280_0000 | second << 5,  // movk x0, #second
            0xd2a0_0002,                // movz x2, #0, lsl #16
            0xf280_0002 | first << 5,   // movk x2, #first
            0x9140_0000,                // add x0, x0, #0, lsl #12
            0x9100_0000 | second << 10, // add x0, x0, #second
        ]
    );
}

/// Only variables without a value: the segment has no bytes.
#[test]
fn variables_without_values() {
    let (mut unit, text) = start(X86, &[0; 4]);
    let zeros = unit.space(".tbss", TLS, 8, 8);
    let kind = (elf::STB_GLOBAL, elf::STT_TLS);
    let symbol = unit.symbol("only", kind, SymbolSection::Section(zeros), 0, 8);
    unit.relocate(text, 0, symbol, elf::R_X86_64_TPOFF32, 0);
    let image = link(&[&unit]);
    let segment = image.segment(elf::PT_TLS);
    assert_eq!((segment.p_filesz.get(LE), segment.p_memsz.get(LE)), (0, 8));
    assert_eq!(image.word(image.entry()).cast_signed(), -8);
}
