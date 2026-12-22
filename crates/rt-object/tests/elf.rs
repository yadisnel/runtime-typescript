//! Writes relocatable files and reads their headers, symbols and relocations back at the offsets of the ELF format.

use rt_object::write::{Object, Relocation, StandardSection, Symbol, SymbolSection};
use rt_object::{
    Architecture, BinaryFormat, Endianness, RelocationFlags, SectionKind, SymbolFlags, SymbolKind,
    SymbolScope, elf,
};

const SECTION_HEADER: usize = 64;
const SYMBOL: usize = 24;
const RELA: usize = 24;

struct File(Vec<u8>);

impl File {
    fn number(&self, offset: usize, size: usize) -> u64 {
        self.0[offset..offset + size]
            .iter()
            .rev()
            .fold(0, |value, byte| value << 8 | u64::from(*byte))
    }

    fn index(&self, offset: usize, size: usize) -> usize {
        usize::try_from(self.number(offset, size)).expect("an offset of the file")
    }

    fn text(&self, offset: usize) -> &str {
        let end = offset
            + self.0[offset..]
                .iter()
                .position(|b| *b == 0)
                .expect("the end of the name");
        std::str::from_utf8(&self.0[offset..end]).expect("an ASCII name")
    }

    /// The offset of the header of section `index`.
    fn header(&self, index: usize) -> usize {
        self.index(40, 8) + index * SECTION_HEADER
    }

    /// The offset of the contents of section `index`.
    fn contents(&self, index: usize) -> usize {
        self.index(self.header(index) + 24, 8)
    }

    fn section(&self, name: &str) -> usize {
        let names = self.contents(self.index(62, 2));
        (0..self.index(60, 2))
            .find(|i| self.text(names + self.index(self.header(*i), 4)) == name)
            .unwrap_or_else(|| panic!("no section {name}"))
    }

    /// The offset of the entry of a symbol and its index.
    fn symbol(&self, name: &str) -> (usize, usize) {
        let (table, names) = (
            self.contents(self.section(".symtab")),
            self.contents(self.section(".strtab")),
        );
        let count = self.index(self.header(self.section(".symtab")) + 32, 8) / SYMBOL;
        (0..count)
            .map(|i| (table + i * SYMBOL, i))
            .find(|(at, _)| self.text(names + self.index(*at, 4)) == name)
            .unwrap_or_else(|| panic!("no symbol {name}"))
    }
}

fn symbol(name: &str, kind: SymbolKind, scope: SymbolScope) -> Symbol {
    Symbol {
        name: name.into(),
        value: 0,
        size: 0,
        kind,
        scope,
        weak: false,
        section: SymbolSection::Undefined,
        flags: SymbolFlags::None,
    }
}

fn file(architecture: Architecture, call: elf::RelocationType) -> File {
    let mut object = Object::new(BinaryFormat::Elf, architecture, Endianness::Little);
    let text = object.section_id(StandardSection::Text);
    let main = object.add_symbol(symbol("main", SymbolKind::Text, SymbolScope::Dynamic));
    object.add_symbol_data(main, text, &[0; 6], 16);
    let second = object.add_symbol(symbol("second", SymbolKind::Text, SymbolScope::Compilation));
    assert_eq!(object.add_symbol_data(second, text, &[0xcc; 8], 16), 16);
    let extern_function =
        object.add_symbol(symbol("rt_alloc", SymbolKind::Text, SymbolScope::Unknown));
    object
        .add_relocation(
            text,
            Relocation {
                offset: 1,
                symbol: extern_function,
                addend: -4,
                flags: RelocationFlags::Elf { r_type: call },
            },
        )
        .expect("a relocation of the target");
    let bss = object.section_id(StandardSection::UninitializedTls);
    let counter = object.add_symbol(symbol("counter", SymbolKind::Tls, SymbolScope::Linkage));
    object.add_symbol_bss(counter, bss, 8, 8);
    let lines = object.add_section(Vec::new(), b".rt_lines".to_vec(), SectionKind::ReadOnlyData);
    object.append_section_data(lines, b"RTLN", 4);
    File(object.write().expect("a file"))
}

#[test]
fn header_sections_symbols_and_relocations() {
    for (architecture, machine, call) in [
        (Architecture::X86_64, elf::EM_X86_64, elf::R_X86_64_PLT32),
        (
            Architecture::Aarch64,
            elf::EM_AARCH64,
            elf::R_AARCH64_CALL26,
        ),
    ] {
        let file = file(architecture, call);
        assert_eq!(file.0[..7], [0x7f, b'E', b'L', b'F', 2, 1, 1]);
        assert_eq!(file.number(16, 2), u64::from(elf::ET_REL.0));
        assert_eq!(file.number(18, 2), u64::from(machine.0));

        let text = file.section(".text");
        assert_eq!(file.number(file.header(text) + 32, 8), 24);
        assert_eq!(file.0[file.contents(text) + 16], 0xcc);
        let lines = file.contents(file.section(".rt_lines"));
        assert_eq!(&file.0[lines..lines + 4], b"RTLN");
        assert_eq!(
            file.number(file.header(file.section(".tbss")) + 4, 4),
            u64::from(elf::SHT_NOBITS.0)
        );

        let (second, _) = file.symbol("second");
        assert_eq!(
            (file.number(second + 8, 8), file.number(second + 16, 8)),
            (16, 8)
        );
        assert_eq!(file.index(second + 6, 2), text);
        let (main, _) = file.symbol("main");
        assert_eq!(file.0[main + 4], elf::STB_GLOBAL.0 << 4 | elf::STT_FUNC.0);
        let (counter, _) = file.symbol("counter");
        assert_eq!(file.0[counter + 4], elf::STB_GLOBAL.0 << 4 | elf::STT_TLS.0);

        let relocations = file.section(".rela.text");
        assert_eq!(file.index(file.header(relocations) + 32, 8), RELA);
        let rela = file.contents(relocations);
        let (undefined, index) = file.symbol("rt_alloc");
        assert_eq!(file.number(undefined + 6, 2), 0);
        assert_eq!(file.number(rela, 8), 1);
        assert_eq!(
            file.number(rela + 8, 8),
            (index as u64) << 32 | u64::from(call.0)
        );
        assert_eq!(file.number(rela + 16, 8), (-4i64).cast_unsigned());
    }
}

#[test]
fn a_generic_relocation_without_an_elf_type_is_an_error() {
    let mut object = Object::new(BinaryFormat::Elf, Architecture::X86_64, Endianness::Little);
    let text = object.section_id(StandardSection::Text);
    let target = object.add_symbol(symbol("f", SymbolKind::Text, SymbolScope::Unknown));
    let flags = RelocationFlags::Generic {
        kind: rt_object::RelocationKind::Absolute,
        encoding: rt_object::RelocationEncoding::Generic,
        size: 24,
    };
    assert!(
        object
            .add_relocation(
                text,
                Relocation {
                    offset: 0,
                    symbol: target,
                    addend: 0,
                    flags
                }
            )
            .is_err()
    );
}
