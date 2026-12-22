//! The unwind information of the executable.

use rt_dwarf::read::{CieOrFde, EhFrame, EhFrameHdr, FrameDescriptionEntry};
use rt_object::elf;
use rt_object::write::{SectionId, SymbolId};

use crate::fixture::{READ, Unit, WRITE, X86, error, link, start};
use crate::image::Image;

const CIE: [u8; 24] = [
    20, 0, 0, 0, 0, 0, 0, 0, 1, b'z', b'R', 0, 1, 0x78, 16, 1, 0x1b, 0x0c, 7, 8, 0x90, 1, 0, 0,
];

/// A CIE and an entry of 16 bytes of code for each function.
pub fn frames(unit: &mut Unit, functions: &[SymbolId]) -> SectionId {
    let mut data = CIE.to_vec();
    for _ in functions {
        let distance = data.len() as u32 + 4;
        for word in [20, distance, 0, 16, 0, 0] {
            data.extend(u32::to_le_bytes(word));
        }
    }
    let section = unit.data(".eh_frame", READ, &data);
    for (&function, offset) in functions.iter().zip((32..).step_by(24)) {
        unit.relocate(section, offset, function, elf::R_X86_64_PC32, 0);
    }
    section
}

/// The entries of the table of the executable, checked against the ones of `.eh_frame`.
fn table(image: &Image) -> Vec<FrameDescriptionEntry<'_>> {
    let segment = image.segment(elf::PT_GNU_EH_FRAME);
    let address = image.address(".eh_frame_hdr");
    assert_eq!(segment.p_vaddr.get(rt_object::LittleEndian), address);
    let header = EhFrameHdr::parse(image.contents(".eh_frame_hdr"), address).expect("the header");
    let start = image.address(".eh_frame");
    assert_eq!(header.eh_frame_ptr().pointer(), start);
    let frames = EhFrame::new(image.contents(".eh_frame"), start);
    let mut entries = Vec::new();
    for item in frames.entries() {
        if let CieOrFde::Fde(entry) = item.expect("an entry") {
            let cie = frames.cie_from_offset(entry.cie_offset()).expect("its CIE");
            entries.push(entry.parse(&cie).expect("the entry"));
        }
    }
    let table: Vec<_> = header
        .table()
        .map(|entry| entry.expect("an entry of the table"))
        .map(|(function, entry)| (function.pointer(), entry.pointer() - start))
        .collect();
    let mut expected: Vec<_> = entries
        .iter()
        .map(|entry| (entry.initial_address(), entry.offset() as u64))
        .collect();
    expected.sort_unstable();
    assert_eq!(table, expected);
    entries
}

fn cies(image: &Image) -> usize {
    EhFrame::new(image.contents(".eh_frame"), 0)
        .entries()
        .filter(|item| matches!(item, Ok(CieOrFde::Cie(_))))
        .count()
}

/// Each function of the executable has its entry, the others none, and equal CIEs are one.
#[test]
fn entries_of_the_functions() {
    let (mut first, text) = start(X86, &[0; 16]);
    let own = first.undefined("_start");
    let used = first.undefined("used");
    first.relocate(text, 0, used, elf::R_X86_64_PC32, -4);
    let unused = first.code(".text.unused", &[0; 16]);
    let unused = first.define("unused", unused, 0);
    frames(&mut first, &[unused, own]);
    let mut second = Unit::new(X86);
    let text = second.code(".text.used", &[0; 16]);
    let symbol = second.define("used", text, 0);
    frames(&mut second, &[symbol]);
    let image = link(&[&first, &second]);
    let addresses: Vec<_> = table(&image)
        .iter()
        .map(|entry| (entry.initial_address(), entry.address_range()))
        .collect();
    assert_eq!(addresses, [(image.entry(), 16), (image.symbol("used"), 16)]);
    assert_eq!(cies(&image), 1);
    assert!(image.contents(".eh_frame").ends_with(&[0; 4]));
}

/// The entry of a repeated function is the one of the first copy, and one without relocation is of no function.
#[test]
fn entries_without_function() {
    let group = || {
        let mut unit = Unit::new(X86);
        let text = unit.code(".text.shared", &[0; 16]);
        let symbol = unit.define("shared", text, 0);
        unit.comdat(symbol, &[text]);
        let own = unit.0.section_symbol(text);
        let value = unit.symbol(
            "absolute",
            (elf::STB_LOCAL, elf::STT_NOTYPE),
            rt_object::write::SymbolSection::Absolute,
            0,
            0,
        );
        frames(&mut unit, &[symbol, own, value]);
        unit
    };
    let (mut unit, text) = start(X86, &[0; 16]);
    let shared = unit.undefined("shared");
    unit.relocate(text, 0, shared, elf::R_X86_64_PC32, -4);
    let mut data = CIE.to_vec();
    data.extend([20, 28, 0, 16, 0, 0].map(u32::to_le_bytes).concat());
    unit.data(".eh_frame", READ, &data);
    let image = link(&[&unit, &group(), &group()]);
    let shared = image.symbol("shared");
    let entries = table(&image);
    // The first object names its function twice.
    let found: Vec<_> = entries
        .iter()
        .map(FrameDescriptionEntry::initial_address)
        .collect();
    assert_eq!(found, [shared, shared]);
}

/// The function that handles the exceptions and its tables stay because of the entry of a function that stays.
#[test]
fn exceptions() {
    let (mut unit, _) = start(X86, &[0; 16]);
    let own = unit.undefined("_start");
    let handler = unit.code(".text.handler", &[0; 4]);
    let handler = unit.define("handler", handler, 0);
    let pointer = unit.data(".data.rel.ro.handler", WRITE, &[0; 8]);
    unit.relocate(pointer, 0, handler, elf::R_X86_64_64, 0);
    let pointer = unit.define("pointer", pointer, 0);
    let actions = unit.data(".gcc_except_table._start", READ, b"actions");
    let actions = unit.define("actions", actions, 0);
    let mut data = vec![24, 0, 0, 0, 0, 0, 0, 0, 1];
    data.extend(b"zPLR\0");
    data.extend([1, 0x78, 16, 7, 0x9b, 0, 0, 0, 0, 0x1b, 0x1b, 0, 0, 0]);
    assert_eq!(data.len(), 28);
    for word in [24u32, 32, 0, 16] {
        data.extend(word.to_le_bytes());
    }
    data.extend([4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let section = unit.data(".eh_frame", READ, &data);
    unit.relocate(section, 19, pointer, elf::R_X86_64_PC32, 0);
    unit.relocate(section, 36, own, elf::R_X86_64_PC32, 0);
    unit.relocate(section, 45, actions, elf::R_X86_64_PC32, 0);
    let image = link(&[&unit]);
    let entries = table(&image);
    assert_eq!(entries.len(), 1);
    let lsda = entries[0].lsda().expect("its table").pointer();
    assert_eq!(lsda, image.symbol("actions"));
    assert_eq!(image.memory(lsda, 7), b"actions");
    let frames = EhFrame::new(image.contents(".eh_frame"), image.address(".eh_frame"));
    let personality = frames.cie_from_offset(0).expect("a CIE").personality();
    assert!(personality.is_some());
    assert_eq!(
        image.relocated(image.symbol("pointer")),
        image.symbol("handler")
    );
}

/// The startup objects of a C compiler name the start of their part, which is the start of all of it.
#[test]
fn the_start_of_the_unwind_information() {
    let (mut unit, text) = start(X86, &[0; 16]);
    let own = unit.undefined("_start");
    frames(&mut unit, &[own]);
    let mut startup = Unit::new(X86);
    let list = startup.data(".eh_frame", READ, b"");
    let list = startup.0.section_symbol(list);
    let user = startup.code(".init", &[0; 4]);
    startup.relocate(user, 0, list, elf::R_X86_64_PC32, -4);
    let _ = text;
    let image = link(&[&unit, &startup]);
    let init = image.address(".init");
    assert_eq!(image.target(init), image.address(".eh_frame"));
}

#[test]
fn damaged_unwind_information() {
    let program = |data: &[u8]| {
        let (mut unit, _) = start(X86, &[0; 16]);
        unit.data(".eh_frame", READ, data);
        error(&[&unit])
    };
    assert!(program(&[200, 0, 0, 0, 1]).starts_with("0.o: in .eh_frame: "));
    let orphan = [20u32, 4, 0, 16, 0, 0].map(u32::to_le_bytes).concat();
    let problem = program(&orphan);
    assert!(problem.starts_with("0.o: in .eh_frame: "), "{problem}");

    let relocated = |r_type, offset| {
        let (mut unit, _) = start(X86, &[0; 16]);
        let own = unit.undefined("_start");
        let section = frames(&mut unit, &[own]);
        unit.relocate(section, offset, own, r_type, 0);
        error(&[&unit])
    };
    assert_eq!(
        relocated(elf::R_X86_64_64, 40),
        "0.o: .eh_frame+0x28: the use of _start: the address is not position-independent"
    );
    let (mut unit, _) = start(X86, &[0; 16]);
    let own = unit.undefined("_start");
    let section = unit.data(
        ".eh_frame",
        READ,
        &[
            &CIE[..],
            &[20, 28, 0, 16, 0, 0].map(u32::to_le_bytes).concat(),
        ]
        .concat(),
    );
    unit.relocate(section, 32, own, elf::R_X86_64_NONE, 0);
    assert_eq!(
        error(&[&unit]),
        "0.o: in .eh_frame: an entry without the address of its function"
    );
    assert_eq!(
        relocated(elf::R_X86_64_PC32, 46),
        "0.o: .eh_frame+0x2e: the use of _start: the place is outside its section"
    );
    assert_eq!(
        relocated(elf::R_X86_64_GOTPCREL, 40),
        "0.o: .eh_frame+0x28: the use of _start: an address without its entry in .got"
    );
}
