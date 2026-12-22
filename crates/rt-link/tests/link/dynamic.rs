//! Executables that a dynamic loader starts, with the functions and the data of shared libraries.

use rt_link::Options;
use rt_object::elf::{self, SymbolType};
use rt_object::write::SymbolSection;
use rt_object::{Architecture, LittleEndian as LE};

use crate::fixture::{ARM, Unit, WRITE, X86, archive, library, start, try_link, words};
use crate::image::{Image, Rela};

const LOADER: &str = "/lib/ld.so.1";
const FUNCTION: SymbolType = elf::STT_FUNC;

fn link(inputs: &[(&str, &[u8])]) -> Result<Image, String> {
    let options = Options {
        interpreter: Some(LOADER),
        ..Options::default()
    };
    try_link(&options, inputs)
        .map(|output| Image::new(output.executable))
        .map_err(|error| error.to_string())
}

/// The name, the version and the binding of each import.
fn imports(image: &Image) -> Vec<(String, Option<String>, elf::SymbolBind)> {
    let file = image.file();
    let symbols = file
        .sections()
        .symbols(&image.0, elf::SHT_DYNSYM)
        .expect("the symbols");
    let versions = file.sections().versions(&image.0).expect("the versions");
    symbols
        .enumerate()
        .skip(1)
        .map(|(index, symbol)| {
            assert_eq!(symbol.st_shndx.get(LE), elf::SHN_UNDEF);
            let name = symbols.symbol_name(&symbol).expect("a name");
            let version = versions
                .version(versions.version_index(index).index())
                .expect("a version")
                .map(|version| {
                    let file = version.file().expect("a library");
                    format!(
                        "{}@{}",
                        String::from_utf8_lossy(version.name()),
                        String::from_utf8_lossy(file)
                    )
                });
            let name = String::from_utf8_lossy(name).into_owned();
            (name, version, symbol.st_bind())
        })
        .collect()
}

fn needed(image: &Image) -> Vec<String> {
    let file = image.file();
    let dynamic = file
        .sections()
        .dynamic_table(&image.0)
        .expect("the dynamic table");
    dynamic
        .iter()
        .filter(|entry| entry.tag == elf::DT_NEEDED)
        .map(|entry| dynamic.string(entry).expect("a name"))
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// A program that calls `exit` and `write`, and has the address of `write` and of `environ` in its data.
fn program(architecture: Architecture) -> Vec<u8> {
    let (code, call, absolute) = if architecture == X86 {
        let code = vec![0xe8, 0, 0, 0, 0, 0xe8, 0, 0, 0, 0];
        (code, elf::R_X86_64_PLT32, elf::R_X86_64_64)
    } else {
        let code = words(&[0x9400_0000, 0x9400_0000]);
        (code, elf::R_AARCH64_CALL26, elf::R_AARCH64_ABS64)
    };
    let (mut unit, text) = start(architecture, &code);
    let (exit, write) = (unit.undefined("exit"), unit.weak("write"));
    let environ = unit.undefined("environ");
    let (places, addend) = if architecture == X86 {
        ([1, 6], -4)
    } else {
        ([0, 4], 0)
    };
    unit.relocate(text, places[0], exit, call, addend);
    unit.relocate(text, places[1], write, call, addend);
    let table = elf::SectionFlags(WRITE.0 | elf::SHF_GNU_RETAIN.0);
    let table = unit.data(".data.rel.ro", table, &[0; 16]);
    unit.define("table", table, 0);
    unit.relocate(table, 0, write, absolute, 0);
    unit.relocate(table, 8, environ, absolute, 8);
    unit.finish()
}

fn libraries(machine: elf::Machine) -> [Vec<u8>; 3] {
    let c = [
        ("exit", FUNCTION, Some("C_1")),
        ("write", FUNCTION, Some("C_2")),
        ("read", FUNCTION, Some("C_3")),
    ];
    let other = [("environ", elf::STT_OBJECT, None)];
    [
        library(machine, Some("libc.so.6"), &c),
        library(machine, None, &other),
        library(machine, Some("libunused.so"), &[("exit", FUNCTION, None)]),
    ]
}

fn dynamic_program(architecture: Architecture, machine: elf::Machine) -> Image {
    let [c, other, unused] = libraries(machine);
    let inputs = [
        ("a.o", &program(architecture)[..]),
        ("libc.so", &c),
        ("/usr/lib/libother.so", &other),
        ("libunused.so", &unused),
    ];
    let image = link(&inputs).expect("a link");
    assert_eq!(image.contents(".interp"), b"/lib/ld.so.1\0");
    assert_eq!(image.segments(elf::PT_INTERP).len(), 1);
    // Only the libraries that give something, the second one with the name of its file.
    assert_eq!(needed(&image), ["libc.so.6", "libother.so"]);
    let global = elf::STB_GLOBAL;
    let names = [
        ("exit", Some("C_1@libc.so.6"), global),
        ("write", Some("C_2@libc.so.6"), elf::STB_WEAK),
        ("environ", None, global),
    ];
    assert_eq!(
        imports(&image),
        names.map(|(name, version, bind)| (name.into(), version.map(String::from), bind))
    );
    for (tag, section) in [
        (elf::DT_SYMTAB, ".dynsym"),
        (elf::DT_STRTAB, ".dynstr"),
        (elf::DT_GNU_HASH, ".gnu.hash"),
        (elf::DT_VERSYM, ".gnu.version"),
        (elf::DT_VERNEED, ".gnu.version_r"),
    ] {
        assert_eq!(image.tag(tag), Some(image.address(section)));
    }
    assert_eq!(image.tag(elf::DT_VERNEEDNUM), Some(1));
    assert_eq!(image.tag(elf::DT_FLAGS), Some(8));
    image
}

/// The relocations of the program: the two words of its data and the two functions that it calls.
fn check_relocations(image: &Image, absolute: elf::RelocationType, entry: elf::RelocationType) {
    let table = image.symbol("table");
    let got = image.address(".got");
    let rela = |place, r_type, symbol, addend| Rela {
        place,
        r_type,
        symbol,
        addend,
    };
    assert_eq!(
        image.relocations(),
        [
            rela(table, absolute, 2, 0),
            rela(table + 8, absolute, 3, 8),
            rela(got, entry, 1, 0),
            rela(got + 8, entry, 2, 0),
        ]
    );
}

#[test]
fn a_dynamic_program_of_x86_64() {
    let image = dynamic_program(X86, elf::EM_X86_64);
    check_relocations(&image, elf::R_X86_64_64, elf::R_X86_64_GLOB_DAT);
    let plt = image.address(".plt");
    for (call, entry) in [(1, plt), (6, plt + 16)] {
        assert_eq!(image.target(image.entry() + call), entry);
        // endbr64; bnd jmp *entry(%rip)
        assert_eq!(
            image.memory(entry, 7),
            [0xf3, 0x0f, 0x1e, 0xfa, 0xf2, 0xff, 0x25]
        );
        assert_eq!(
            image.target(entry + 7),
            image.address(".got") + (entry - plt) / 2
        );
    }
}

#[test]
fn a_dynamic_program_of_aarch64() {
    let image = dynamic_program(ARM, elf::EM_AARCH64);
    check_relocations(&image, elf::R_AARCH64_ABS64, elf::R_AARCH64_GLOB_DAT);
    let plt = image.address(".plt");
    for (call, entry) in [(0, plt), (4, plt + 16)] {
        assert_eq!(image.branch(image.entry() + call), entry);
        let got = image.page(entry) + image.low(entry + 4) * 8;
        assert_eq!(got, image.address(".got") + (entry - plt) / 2);
    }
}

/// A program with a loader that uses no library has only what the loader reads.
#[test]
fn a_dynamic_program_without_libraries() {
    let (unit, _) = start(X86, &[0xc3]);
    let image = link(&[("a.o", &unit.finish())]).expect("a link");
    assert!(needed(&image).is_empty() && imports(&image).is_empty());
    assert!(image.find(".gnu.version_r").is_none());
    assert!(image.tag(elf::DT_SYMTAB).is_some());
}

/// Two libraries with versions, one symbol with an old version, and two symbols of the same version.
#[test]
fn versions_of_several_libraries() {
    let first = [
        ("one", FUNCTION, Some("-A_1")),
        ("one", FUNCTION, Some("A_2")),
        ("two", FUNCTION, Some("A_2")),
    ];
    let first = library(elf::EM_X86_64, Some("a.so"), &first);
    let second = [("three", FUNCTION, Some("B_1"))];
    let second = library(elf::EM_X86_64, Some("b.so"), &second);
    let (mut unit, text) = start(X86, &[0; 12]);
    for (name, offset) in [("one", 0), ("two", 4), ("three", 8)] {
        let symbol = unit.undefined(name);
        unit.relocate(text, offset, symbol, elf::R_X86_64_PLT32, -4);
    }
    let image = link(&[("a.o", &unit.finish()), ("a", &first), ("b", &second)]).expect("a link");
    let versions: Vec<_> = imports(&image)
        .into_iter()
        .map(|import| import.1.expect("a version"))
        .collect();
    assert_eq!(versions, ["A_2@a.so", "A_2@a.so", "B_1@b.so"]);
    assert_eq!(image.tag(elf::DT_VERNEEDNUM), Some(2));
}

/// The first input that has a symbol gives it, and an object of the program goes before all of them.
#[test]
fn archives_and_libraries() {
    let member = {
        let mut unit = Unit::new(X86);
        let text = unit.code(".text.one", &[1; 4]);
        unit.define("one", text, 0);
        unit.finish()
    };
    let archive = archive(&[("one.o", &["one"], member.clone())]);
    let shared = library(elf::EM_X86_64, Some("one.so"), &[("one", FUNCTION, None)]);
    let (mut unit, text) = start(X86, &[0; 4]);
    let one = unit.undefined("one");
    unit.relocate(text, 0, one, elf::R_X86_64_PLT32, -4);
    let unit = unit.finish();
    let inputs = [("a.o", &unit[..]), ("one.a", &archive), ("one.so", &shared)];
    assert!(needed(&link(&inputs).expect("a link")).is_empty());
    let inputs = [("a.o", &unit[..]), ("one.so", &shared), ("one.a", &archive)];
    assert_eq!(needed(&link(&inputs).expect("a link")), ["one.so"]);
    let inputs = [("a.o", &unit[..]), ("one.so", &shared), ("one.o", &member)];
    assert!(needed(&link(&inputs).expect("a link")).is_empty());
}

/// A thread variable of a library: the loader puts its offset in the GOT.
#[test]
fn thread_variables_of_a_library() {
    let shared = library(
        elf::EM_X86_64,
        Some("t.so"),
        &[("errno", elf::STT_TLS, None)],
    );
    let code = [
        0x48, 0x8b, 0x05, 0, 0, 0, 0, // mov errno@GOTTPOFF(%rip), %rax
        0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0, // data16 lea errno@TLSGD(%rip), %rdi
        0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0, // call __tls_get_addr
    ];
    let (mut unit, text) = start(X86, &code);
    let errno = unit.undefined("errno");
    let call = unit.undefined("__tls_get_addr");
    unit.relocate(text, 3, errno, elf::R_X86_64_GOTTPOFF, -4);
    unit.relocate(text, 11, errno, elf::R_X86_64_TLSGD, -4);
    unit.relocate(text, 19, call, elf::R_X86_64_PLT32, -4);
    let image = link(&[("a.o", &unit.finish()), ("t.so", &shared)]).expect("a link");
    let entry = image.entry();
    let got = image.address(".got");
    assert_eq!(image.memory(entry, 3), [0x48, 0x8b, 0x05]);
    assert_eq!(image.target(entry + 3), got);
    // add errno@GOTTPOFF(%rip), %rax
    assert_eq!(image.memory(entry + 16, 3), [0x48, 0x03, 0x05]);
    assert_eq!(image.target(entry + 19), got);
    let relocations = image.relocations();
    assert_eq!(relocations.len(), 1);
    assert_eq!(relocations[0].r_type, elf::R_X86_64_TPOFF64);

    let shared = library(
        elf::EM_AARCH64,
        Some("t.so"),
        &[("errno", elf::STT_TLS, None)],
    );
    let code = [0x9000_0000, 0xf940_0001, 0x9100_0000, 0xd63f_0020];
    let (mut unit, text) = start(ARM, &words(&code));
    let errno = unit.undefined("errno");
    for (offset, r_type) in [
        (0, elf::R_AARCH64_TLSDESC_ADR_PAGE21),
        (4, elf::R_AARCH64_TLSDESC_LD64_LO12),
        (8, elf::R_AARCH64_TLSDESC_ADD_LO12),
        (12, elf::R_AARCH64_TLSDESC_CALL),
    ] {
        unit.relocate(text, offset, errno, r_type, 0);
    }
    let image = link(&[("a.o", &unit.finish()), ("t.so", &shared)]).expect("a link");
    // adrp x0, entry; ldr x0, [x0, entry]
    let got = image.page(image.entry() + 8) + image.low(image.entry() + 12) * 8;
    assert_eq!(got, image.address(".got"));
    assert_eq!(image.relocations()[0].r_type, elf::R_AARCH64_TLS_TPREL);
}

/// The indirect functions of a library are resolved by the loader; its data needs code that takes the address from
/// the GOT.
#[test]
fn uses_that_depend_on_the_library() {
    let exports = [
        ("memcpy", elf::STT_GNU_IFUNC, None),
        ("environ", elf::STT_OBJECT, None),
    ];
    let shared = library(elf::EM_X86_64, Some("c.so"), &exports);
    let program = |name, r_type| {
        let (mut unit, text) = start(X86, &[0; 4]);
        let symbol = unit.undefined(name);
        unit.relocate(text, 0, symbol, r_type, -4);
        link(&[("a.o", &unit.finish()), ("c.so", &shared)])
    };
    let image = program("memcpy", elf::R_X86_64_PLT32).expect("a link");
    assert_eq!(imports(&image)[0].0, "memcpy");
    let problem = "a.o: environ is used in .text._start by code that is not position-independent";
    let failed = program("environ", elf::R_X86_64_PC32);
    assert_eq!(failed.err().as_deref(), Some(problem));
}

#[test]
fn damaged_libraries() {
    let (unit, _) = start(X86, &[0xc3]);
    let unit = unit.finish();
    let good = library(elf::EM_X86_64, Some("c.so"), &[("f", FUNCTION, Some("V"))]);
    let static_link = try_link(&Options::default(), &[("a.o", &unit), ("c.so", &good)]);
    assert_eq!(
        static_link.expect_err("an error").to_string(),
        "c.so: a static executable cannot use a shared library"
    );
    for position in 0..good.len() {
        let mut damaged = good.clone();
        damaged[position] = 0xff;
        // Whatever it is, never a panic.
        if let Err(problem) = link(&[("a.o", &unit), ("c.so", &damaged)]) {
            assert!(problem.starts_with("c.so: "), "{problem}");
        }
    }
    let kind = (elf::STB_GLOBAL, FUNCTION);
    let mut other = Unit::new(X86);
    other.symbol("f", kind, SymbolSection::Undefined, 0, 0);
    assert!(link(&[("a.o", &unit), ("b.o", &other.finish()), ("c.so", &good)]).is_ok());
}
