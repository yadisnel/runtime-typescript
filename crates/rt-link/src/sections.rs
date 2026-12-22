//! The sections of the output: their names and their order.

use rt_object::elf::{self, SectionFlags, SectionType};

/// The sections whose name can go on after a dot, and where they go.
const FAMILIES: [(&[u8], &[u8]); 11] = [
    (b".text", b".text"),
    (b".rodata", b".rodata"),
    (b".data.rel.ro", b".data.rel.ro"),
    (b".bss.rel.ro", b".data.rel.ro"),
    (b".data", b".data"),
    (b".bss", b".bss"),
    (b".tdata", b".tdata"),
    (b".tbss", b".tbss"),
    (b".init_array", b".init_array"),
    (b".fini_array", b".fini_array"),
    (b".gcc_except_table", b".gcc_except_table"),
];

/// The output section of a section with this name.
pub(crate) fn output_name(name: &[u8]) -> &[u8] {
    let family = FAMILIES.iter().find(|(prefix, _)| {
        name.strip_prefix(*prefix)
            .is_some_and(|rest| matches!(rest, [] | [b'.', ..]))
    });
    family.map_or(name, |(_, output)| output)
}

/// The order in which the functions of an `.init_array` with this name run. The ones without a number are the last.
pub(crate) fn priority(name: &[u8]) -> u32 {
    let number = name
        .rsplit(|&byte| byte == b'.')
        .next()
        .and_then(|last| std::str::from_utf8(last).ok());
    number
        .and_then(|number| number.parse().ok())
        .unwrap_or(u32::MAX)
}

/// The parts of the memory of the program, each with its own permissions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    ReadOnly,
    Code,
    /// Written by the dynamic relocations, and read-only after them.
    Relocated,
    Data,
}

impl Group {
    pub(crate) const ALL: [Self; 4] = [Self::ReadOnly, Self::Code, Self::Relocated, Self::Data];

    pub(crate) fn of(name: &[u8], sh_type: SectionType, flags: SectionFlags) -> Self {
        let relocated = flags.contains(elf::SHF_TLS)
            || matches!(
                sh_type,
                elf::SHT_INIT_ARRAY | elf::SHT_FINI_ARRAY | elf::SHT_PREINIT_ARRAY
            )
            || matches!(name, b".data.rel.ro" | b".dynamic" | b".got")
            || name.starts_with(b".rt_");
        if flags.contains(elf::SHF_EXECINSTR) {
            Self::Code
        } else if !flags.contains(elf::SHF_WRITE) {
            Self::ReadOnly
        } else if relocated {
            Self::Relocated
        } else {
            Self::Data
        }
    }

    pub(crate) fn flags(self) -> elf::ProgramFlags {
        match self {
            Self::ReadOnly => elf::PF_R,
            Self::Code => elf::PF_R | elf::PF_X,
            Self::Relocated | Self::Data => elf::PF_R | elf::PF_W,
        }
    }
}

/// The order of the sections: the ones the loader reads first, and the ones without bytes at the end of their group.
pub(crate) fn rank(name: &[u8], sh_type: SectionType, flags: SectionFlags) -> (Group, u8) {
    let place = if name == b".interp" {
        0
    } else if sh_type == elf::SHT_NOTE {
        1
    } else if flags.contains(elf::SHF_TLS) {
        if sh_type == elf::SHT_NOBITS { 3 } else { 2 }
    } else if sh_type == elf::SHT_NOBITS {
        5
    } else {
        4
    };
    (Group::of(name, sh_type, flags), place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for (name, output) in [
            (&b".text"[..], &b".text"[..]),
            (b".text.main", b".text"),
            (b".textual", b".textual"),
            (b".data.rel.ro.local", b".data.rel.ro"),
            (b".bss.rel.ro.x", b".data.rel.ro"),
            (b".data.x", b".data"),
            (b".rt_assets", b".rt_assets"),
        ] {
            assert_eq!(output_name(name), output);
        }
        assert_eq!(priority(b".init_array.00100"), 100);
        assert_eq!(priority(b".init_array"), u32::MAX);
    }

    #[test]
    fn groups() {
        let alloc = elf::SHF_ALLOC;
        let write = alloc | elf::SHF_WRITE;
        let bits = elf::SHT_PROGBITS;
        for (name, sh_type, flags, group) in [
            (&b".rodata"[..], bits, alloc, Group::ReadOnly),
            (b".text", bits, alloc | elf::SHF_EXECINSTR, Group::Code),
            (b".tdata", bits, write | elf::SHF_TLS, Group::Relocated),
            (b".init_array", elf::SHT_INIT_ARRAY, write, Group::Relocated),
            (b".got", bits, write, Group::Relocated),
            (b".rt_types", bits, write, Group::Relocated),
            (b".rt_types", bits, alloc, Group::ReadOnly),
            (b".data", bits, write, Group::Data),
        ] {
            assert_eq!(Group::of(name, sh_type, flags), group);
        }
        let zeros = rank(b".bss", elf::SHT_NOBITS, write);
        assert!(rank(b".data", bits, write) < zeros);
        assert!(rank(b".interp", bits, alloc) < rank(b".note.x", elf::SHT_NOTE, alloc));
        assert!(
            rank(b".tdata", bits, write | elf::SHF_TLS)
                < rank(b".tbss", elf::SHT_NOBITS, write | elf::SHF_TLS)
        );
    }
}
