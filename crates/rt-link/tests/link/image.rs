//! What a linked executable says of itself.

use rt_object::LittleEndian as LE;
use rt_object::elf;
use rt_object::read::elf::{ElfFile, ProgramHeader, SectionHeader};

/// A dynamic relocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rela {
    pub place: u64,
    pub r_type: elf::RelocationType,
    pub symbol: u32,
    pub addend: i64,
}

pub struct Image(pub Vec<u8>);

impl Image {
    /// Takes an executable and checks what all of them have.
    pub fn new(bytes: Vec<u8>) -> Self {
        let image = Self(bytes);
        image.check();
        image
    }

    pub fn file(&self) -> ElfFile<'_> {
        ElfFile::parse(&self.0).expect("an ELF file")
    }

    pub fn segments(&self, p_type: elf::ProgramType) -> Vec<ProgramHeader> {
        let segments = self.file().segments();
        segments
            .iter()
            .filter(|segment| segment.p_type.get(LE) == p_type)
            .collect()
    }

    pub fn segment(&self, p_type: elf::ProgramType) -> ProgramHeader {
        let segments = self.segments(p_type);
        assert_eq!(segments.len(), 1, "one segment of {p_type:?}");
        segments[0]
    }

    fn check(&self) {
        let file = self.file();
        assert_eq!(file.header().e_type.get(LE), elf::ET_DYN);
        let page = match file.header().e_machine.get(LE) {
            elf::EM_X86_64 => 0x1000,
            _ => 0x1_0000,
        };
        let mut end = 0;
        let loads = self.segments(elf::PT_LOAD);
        for (position, load) in loads.iter().enumerate() {
            let (offset, address) = (load.p_offset.get(LE), load.p_vaddr.get(LE));
            let align = load.p_align.get(LE);
            assert!(align >= page && offset % align == address % align);
            assert!(position == 0 || address / page > (end - 1) / page);
            assert!(load.p_filesz.get(LE) <= load.p_memsz.get(LE));
            let flags = load.p_flags.get(LE);
            assert!(!flags.contains(elf::PF_W) || !flags.contains(elf::PF_X));
            end = address + load.p_memsz.get(LE);
        }
        // The relocated data ends with its page, and is all of its segment.
        let relro = self.segment(elf::PT_GNU_RELRO);
        let relro_end = relro.p_vaddr.get(LE) + relro.p_memsz.get(LE);
        assert_eq!(relro_end % page, 0);
        assert!(loads.iter().any(|load| {
            load.p_vaddr.get(LE) == relro.p_vaddr.get(LE)
                && load.p_memsz.get(LE) == relro.p_memsz.get(LE)
        }));
        let stack = self.segment(elf::PT_GNU_STACK).p_flags.get(LE);
        assert_eq!(stack, elf::PF_R | elf::PF_W);
        let headers = self.segment(elf::PT_PHDR);
        assert_eq!(headers.p_offset.get(LE), file.header().e_phoff.get(LE));
        self.check_sections(&loads);
    }

    fn check_sections(&self, loads: &[ProgramHeader]) {
        let file = self.file();
        for (_, section) in file.sections().enumerate() {
            let address = section.sh_addr.get(LE);
            let align = section.sh_addralign.get(LE).max(1);
            assert_eq!(address % align, 0);
            if !section.sh_flags.get(LE).contains(elf::SHF_ALLOC)
                || section.sh_flags.get(LE).contains(elf::SHF_TLS)
            {
                continue;
            }
            let load = loads.iter().find(|load| {
                (load.p_vaddr.get(LE)..=load.p_vaddr.get(LE) + load.p_memsz.get(LE))
                    .contains(&address)
                    && address + section.sh_size.get(LE)
                        <= load.p_vaddr.get(LE) + load.p_memsz.get(LE)
            });
            let load = load.expect("a segment of the section");
            if section.sh_type.get(LE) != elf::SHT_NOBITS {
                assert_eq!(
                    section.sh_offset.get(LE) - load.p_offset.get(LE),
                    address - load.p_vaddr.get(LE)
                );
            }
        }
    }

    pub fn entry(&self) -> u64 {
        self.file().header().e_entry.get(LE)
    }

    pub fn sections(&self) -> Vec<String> {
        let file = self.file();
        let sections = file.sections();
        sections
            .enumerate()
            .map(|(_, section)| sections.section_name(&section).expect("a name"))
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect()
    }

    pub fn find(&self, name: &str) -> Option<SectionHeader> {
        let file = self.file();
        let found = file.sections().section_by_name(name.as_bytes());
        found.map(|(_, section)| section)
    }

    pub fn section(&self, name: &str) -> SectionHeader {
        self.find(name)
            .unwrap_or_else(|| panic!("no section {name}"))
    }

    pub fn address(&self, name: &str) -> u64 {
        self.section(name).sh_addr.get(LE)
    }

    pub fn contents(&self, name: &str) -> &[u8] {
        self.section(name).data(&self.0).expect("the contents")
    }

    /// The value of a symbol of the table of symbols.
    pub fn try_symbol(&self, name: &str) -> Option<u64> {
        let file = self.file();
        let symbols = file
            .sections()
            .symbols(&self.0, elf::SHT_SYMTAB)
            .expect("the symbols");
        symbols
            .enumerate()
            .find(|(_, symbol)| symbols.symbol_name(symbol) == Ok(name.as_bytes()))
            .map(|(_, symbol)| symbol.st_value.get(LE))
    }

    pub fn symbol(&self, name: &str) -> u64 {
        self.try_symbol(name)
            .unwrap_or_else(|| panic!("no symbol {name}"))
    }

    /// The bytes of the memory of the program when it starts, before its relocations.
    pub fn memory(&self, address: u64, len: u64) -> &[u8] {
        let load = self
            .segments(elf::PT_LOAD)
            .into_iter()
            .find(|load| {
                let start = load.p_vaddr.get(LE);
                start <= address && address + len <= start + load.p_filesz.get(LE)
            })
            .unwrap_or_else(|| panic!("no bytes at {address:#x}"));
        let offset = (address - load.p_vaddr.get(LE) + load.p_offset.get(LE)) as usize;
        &self.0[offset..offset + len as usize]
    }

    pub fn word(&self, address: u64) -> u32 {
        u32::from_le_bytes(self.memory(address, 4).try_into().expect("four bytes"))
    }

    pub fn long(&self, address: u64) -> u64 {
        u64::from_le_bytes(self.memory(address, 8).try_into().expect("eight bytes"))
    }

    /// The target of the 32-bit distance at `address`, from the end of its instruction.
    pub fn target(&self, address: u64) -> u64 {
        let distance = i64::from(self.word(address).cast_signed());
        (address + 4).wrapping_add_signed(distance)
    }

    /// The target of the `bl` or the `b` at `address`.
    pub fn branch(&self, address: u64) -> u64 {
        let distance = (self.word(address) << 6).cast_signed() >> 4;
        address.wrapping_add_signed(distance.into())
    }

    /// The page of the `adrp` at `address`.
    pub fn page(&self, address: u64) -> u64 {
        let word = self.word(address);
        let pages = ((word >> 5 & 0x7_ffff) << 2 | word >> 29 & 3) << 11;
        let distance = i64::from(pages.cast_signed() >> 11) << 12;
        (address & !0xfff).wrapping_add_signed(distance)
    }

    /// The 12-bit operand of the `add` or the `ldr` at `address`.
    pub fn low(&self, address: u64) -> u64 {
        u64::from(self.word(address) >> 10 & 0xfff)
    }

    pub fn relocations(&self) -> Vec<Rela> {
        let Some(section) = self.find(".rela.dyn") else {
            return Vec::new();
        };
        let (relocations, _) = section
            .rela(&self.0)
            .expect("the relocations")
            .expect("a table of them");
        relocations
            .iter()
            .map(|rela| Rela {
                place: rela.r_offset.get(LE),
                r_type: rela.r_type(LE, false),
                symbol: rela.r_sym(LE, false),
                addend: rela.r_addend.get(LE),
            })
            .collect()
    }

    /// The address that the program puts at `place` when it starts.
    pub fn relocated(&self, place: u64) -> u64 {
        let relocations = self.relocations();
        let rela = relocations.iter().find(|rela| rela.place == place);
        let rela = rela.unwrap_or_else(|| panic!("no relocation at {place:#x}"));
        assert_eq!(rela.symbol, 0);
        rela.addend.cast_unsigned()
    }

    /// The entries of `.dynamic` without the strings.
    pub fn dynamic(&self) -> Vec<(elf::DynamicTag, u64)> {
        let segment = self.segment(elf::PT_DYNAMIC);
        let start = segment.p_vaddr.get(LE);
        let entries = (start..start + segment.p_memsz.get(LE)).step_by(16);
        entries
            .map(|entry| {
                (
                    elf::DynamicTag(self.long(entry).cast_signed()),
                    self.long(entry + 8),
                )
            })
            .collect()
    }

    pub fn tag(&self, tag: elf::DynamicTag) -> Option<u64> {
        let entries = self.dynamic();
        entries
            .iter()
            .find(|entry| entry.0 == tag)
            .map(|entry| entry.1)
    }
}
