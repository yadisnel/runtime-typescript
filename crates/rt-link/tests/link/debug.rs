//! The symbols and the debugging information: in the executable, left out, or in their own file.

use rt_link::{Debug, Options, Output};
use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::write::SymbolSection;

use crate::fixture::{NONE, READ, TLS, Unit, WRITE, X86, error, start, try_link};
use crate::image::Image;

fn unit() -> Unit {
    let (mut unit, text) = start(X86, &[0xc3; 16]);
    unit.0.add_file_symbol(b"app.c".to_vec());
    let local = (elf::STB_LOCAL, elf::STT_FUNC);
    let place = SymbolSection::Section(text);
    unit.symbol("inner", local, place, 8, 8);
    unit.symbol(".Lblock", local, place, 12, 0);
    let unused = unit.code(".text.unused", &[0xc3; 16]);
    let unused = unit.define("unused", unused, 0);
    let own = unit.undefined("_start");
    let zeros = unit.space(
        ".bss.x",
        elf::SectionFlags(WRITE.0 | elf::SHF_GNU_RETAIN.0),
        8,
        64,
    );
    unit.define("zeros", zeros, 0);
    let thread = unit.section(
        ".tdata",
        elf::SHT_PROGBITS,
        elf::SectionFlags(TLS.0 | elf::SHF_GNU_RETAIN.0),
        8,
        &[0; 16],
    );
    let kind = (elf::STB_GLOBAL, elf::STT_TLS);
    let variable = unit.symbol("variable", kind, SymbolSection::Section(thread), 8, 8);
    let info = unit.data(".debug_info", NONE, &[0xff; 32]);
    unit.relocate(info, 0, own, elf::R_X86_64_64, 3);
    unit.relocate(info, 8, unused, elf::R_X86_64_64, 3);
    unit.relocate(info, 16, variable, elf::R_X86_64_DTPOFF64, 0);
    let ranges = unit.data(".debug_ranges", NONE, &[0xff; 16]);
    unit.relocate(ranges, 0, unused, elf::R_X86_64_64, 0);
    let missing = unit.weak("missing");
    unit.relocate(ranges, 8, missing, elf::R_X86_64_64, 0);
    let strings = unit.section(
        ".debug_str",
        elf::SHT_PROGBITS,
        elf::SectionFlags(elf::SHF_MERGE.0 | elf::SHF_STRINGS.0),
        1,
        b"int\0char\0",
    );
    let strings = unit.0.section_symbol(strings);
    unit.relocate(info, 24, strings, elf::R_X86_64_32, 4);
    unit.relocate(info, 28, strings, elf::R_X86_64_NONE, 0);
    unit
}

fn link(debug: Debug<'_>) -> Output {
    let mut other = Unit::new(X86);
    let strings = elf::SectionFlags(elf::SHF_MERGE.0 | elf::SHF_STRINGS.0);
    other.section(".debug_str", elf::SHT_PROGBITS, strings, 1, b"long\0int\0");
    let options = Options {
        build_id: &[1, 2, 3, 4],
        debug,
        ..Options::default()
    };
    let inputs = [("b.o", &other.finish()[..]), ("a.o", &unit().finish())];
    try_link(&options, &inputs).expect("a link")
}

/// The information of the program, with the addresses of an executable.
fn check_information(image: &Image, entry: u64) {
    let info = image.contents(".debug_info");
    let long = |offset: usize| {
        u64::from_le_bytes(info[offset..offset + 8].try_into().expect("eight bytes"))
    };
    assert_eq!(long(0), entry + 3);
    // Code that is not in the executable, and a variable from the start of the storage of its thread.
    assert_eq!((long(8), long(16)), (0, 8));
    let strings = image.contents(".debug_str");
    assert_eq!(strings, b"long\0int\0char\0");
    assert_eq!(info[24..], [9, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]);
    // In a list of ranges a 0 would be its end.
    let ranges = image.contents(".debug_ranges");
    assert_eq!(ranges, [1u64, 1].map(u64::to_le_bytes).concat());

    assert_eq!(image.symbol("_start"), entry);
    assert_eq!(image.symbol("inner"), entry + 8);
    assert_eq!(image.symbol("zeros"), image.address(".bss"));
    assert_eq!(image.symbol("variable"), 8);
    for missing in [".Lblock", "unused", "app.c", "missing"] {
        assert_eq!(image.try_symbol(missing), None);
    }
    let symbols = image.section(".symtab");
    assert_eq!(symbols.sh_info.get(LE), 2);
}

#[test]
fn information_in_the_executable() {
    let output = link(Debug::Keep);
    assert!(output.debug.is_none());
    let image = Image::new(output.executable);
    check_information(&image, image.entry());
}

#[test]
fn information_left_out() {
    let output = link(Debug::Strip);
    assert!(output.debug.is_none());
    let image = Image::new(output.executable);
    let sections = image.sections();
    assert!(sections.iter().all(|name| !name.starts_with(".debug")));
    assert!(image.find(".symtab").is_none());
    // What is loaded does not change.
    let whole = Image::new(link(Debug::Keep).executable);
    assert_eq!(whole.entry(), image.entry());
    assert_eq!(whole.contents(".text"), image.contents(".text"));
}

#[test]
fn information_in_its_own_file() {
    let output = link(Debug::Split("app.debug"));
    let debug = output.debug.expect("the second file");
    let image = Image::new(output.executable);
    assert!(image.find(".symtab").is_none());
    let link = image.contents(".gnu_debuglink");
    assert_eq!(link[..12], *b"app.debug\0\0\0");
    assert_eq!(link.len(), 16);

    let debug = Image(debug);
    check_information(&debug, image.entry());
    // The debugger pairs the two files by their build id, and the second one has no code.
    let id = ".note.gnu.build-id";
    assert_eq!(debug.contents(id), image.contents(id));
    assert_eq!(debug.section(".text").sh_type.get(LE), elf::SHT_NOBITS);
    assert_eq!(debug.address(".text"), image.address(".text"));
    let loads = debug.segments(elf::PT_LOAD);
    assert!(loads.iter().all(|load| load.p_filesz.get(LE) == 0));
}

#[test]
fn damaged_information() {
    let program = |r_type, offset| {
        let (mut unit, _) = start(X86, &[0xc3]);
        let own = unit.undefined("_start");
        let info = unit.data(".debug_info", NONE, &[0; 8]);
        unit.relocate(info, offset, own, r_type, 0);
        unit.data(".rodata", READ, &[0]);
        error(&[&unit])
    };
    assert_eq!(
        program(elf::R_X86_64_PC32, 0),
        "0.o: the relocation 2 of .debug_info is not supported"
    );
    assert_eq!(
        program(elf::R_X86_64_64, 4),
        "0.o: .debug_info+0x4: the use of _start: the place is outside its section"
    );
}

#[test]
fn a_link_says_what_is_left_of_each_object() {
    let output = link(Debug::Strip);
    let image = Image::new(output.executable);
    let sizes = output.sizes;
    // The code of 16 bytes that nothing calls is out, and so is the space of 64, which the file does not hold.
    assert_eq!(sizes.objects, [("a.o".to_owned(), 32)]);
    let of = |name: &str| {
        sizes
            .sections
            .iter()
            .find(|section| section.0 == name)
            .map(|section| section.1)
    };
    assert_eq!(
        (of(".text"), of(".tdata"), of(".bss")),
        (Some(16), Some(16), None)
    );
    assert_eq!(of(".text"), Some(image.contents(".text").len() as u64));
}

/// More relocations than those that a thread takes at once.
const MANY: u64 = 70_000;

/// A section of information with an address for each number of `places`, linked with some threads.
fn long_information(places: impl Iterator<Item = u64>, threads: usize) -> Result<Output, String> {
    let (mut unit, _) = start(X86, &[0xc3; 16]);
    let own = unit.undefined("_start");
    let info = unit.data(".debug_info", NONE, &vec![0; MANY as usize * 8]);
    for place in places {
        unit.relocate(info, place * 8, own, elf::R_X86_64_64, place.cast_signed());
    }
    let options = Options {
        threads,
        ..Options::default()
    };
    try_link(&options, &[("a.o", &unit.finish()[..])]).map_err(|error| error.to_string())
}

#[test]
fn long_information_is_the_same_with_any_number_of_threads() {
    let one = long_information(0..MANY, 1).expect("a link").executable;
    let image = Image::new(one.clone());
    let expected = (0..MANY).flat_map(|place| (image.entry() + place).to_le_bytes());
    assert!(image.contents(".debug_info").iter().copied().eq(expected));
    let several = long_information(0..MANY, 8).expect("a link").executable;
    assert_eq!(one, several);
    // No compiler writes them so, and they are right too.
    let reversed = long_information((0..MANY).rev(), 8).expect("a link");
    assert_eq!(one, reversed.executable);
}

#[test]
fn an_error_in_long_information_says_its_place() {
    for threads in [1, 8] {
        let error = long_information((0..=MANY).filter(|place| *place != 3), threads);
        assert_eq!(
            error.map(|_| ()),
            Err(
                "a.o: .debug_info+0x88b80: the use of _start: the place is outside its section"
                    .into()
            )
        );
    }
}
