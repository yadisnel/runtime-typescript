//! The differences between the two machines.

use rt_object::elf::{self, Machine as ElfMachine, RelocationType};

use crate::relocation::{Place, Relaxation, RelocationKindInfo, Target};
use crate::{aarch64, x86_64};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Machine {
    X86_64,
    Aarch64,
}

/// A change to an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    X86_64(x86_64::RelaxationKind),
    Aarch64(aarch64::RelaxationKind),
}

impl Change {
    /// Changes the instruction. The place and the addend of its relocation can change with it.
    pub(crate) fn apply(self, section: &mut [u8], offset: &mut usize, addend: &mut i64) {
        match self {
            Self::X86_64(kind) => kind.apply(section, offset, addend),
            Self::Aarch64(kind) => kind.apply(section, *offset),
        }
    }

    pub(crate) fn skips_next_relocation(self) -> bool {
        matches!(self, Self::X86_64(kind) if kind.skips_next_relocation())
    }
}

/// The types of the dynamic relocations.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DynamicTypes {
    pub(crate) relative: RelocationType,
    pub(crate) absolute: RelocationType,
    pub(crate) got_entry: RelocationType,
    pub(crate) tp_off: RelocationType,
}

impl Machine {
    pub(crate) fn new(machine: ElfMachine) -> Option<Self> {
        match machine {
            elf::EM_X86_64 => Some(Self::X86_64),
            elf::EM_AARCH64 => Some(Self::Aarch64),
            _ => None,
        }
    }

    pub(crate) fn elf(self) -> ElfMachine {
        match self {
            Self::X86_64 => elf::EM_X86_64,
            Self::Aarch64 => elf::EM_AARCH64,
        }
    }

    /// The largest page of the kernels of the machine: two segments never share one.
    pub(crate) fn page_size(self) -> u64 {
        match self {
            Self::X86_64 => 0x1000,
            Self::Aarch64 => 0x1_0000,
        }
    }

    pub(crate) fn relocation(self, r_type: RelocationType) -> Option<RelocationKindInfo> {
        match self {
            Self::X86_64 => x86_64::relocation_from_raw(r_type),
            Self::Aarch64 => aarch64::relocation_type_from_raw(r_type),
        }
    }

    pub(crate) fn relax(self, place: &Place<'_>, target: Target) -> Option<Relaxation<Change>> {
        match self {
            Self::X86_64 => x86_64::new_relaxation(place, target).map(|new| Relaxation {
                kind: Change::X86_64(new.kind),
                rel_info: new.rel_info,
            }),
            Self::Aarch64 => aarch64::new_relaxation(place, target).map(|new| Relaxation {
                kind: Change::Aarch64(new.kind),
                rel_info: new.rel_info,
            }),
        }
    }

    pub(crate) fn dynamic_types(self) -> DynamicTypes {
        match self {
            Self::X86_64 => DynamicTypes {
                relative: elf::R_X86_64_RELATIVE,
                absolute: elf::R_X86_64_64,
                got_entry: elf::R_X86_64_GLOB_DAT,
                tp_off: elf::R_X86_64_TPOFF64,
            },
            Self::Aarch64 => DynamicTypes {
                relative: elf::R_AARCH64_RELATIVE,
                absolute: elf::R_AARCH64_ABS64,
                got_entry: elf::R_AARCH64_GLOB_DAT,
                tp_off: elf::R_AARCH64_TLS_TPREL,
            },
        }
    }

    /// The distance from the thread pointer to a variable at `address`, when the storage starts at `start`, takes `size`
    /// bytes and is aligned to `align`.
    pub(crate) fn tp_offset(self, address: u64, start: u64, size: u64, align: u64) -> u64 {
        let offset = address.wrapping_sub(start);
        match self {
            // The storage ends at the thread pointer.
            Self::X86_64 => offset.wrapping_sub(size.next_multiple_of(align)),
            // The storage follows the two words of the thread pointer.
            Self::Aarch64 => offset.wrapping_add(aarch64::TLS_TCB_SIZE.next_multiple_of(align)),
        }
    }

    pub(crate) fn plt_entry(self, got: u64, plt: u64) -> Result<[u8; 16], String> {
        match self {
            Self::X86_64 => x86_64::plt_entry(got, plt),
            Self::Aarch64 => aarch64::plt_entry(got, plt),
        }
    }

    /// The target of a relative relocation at `place` whose weak symbol has no definition.
    pub(crate) fn undefined_weak(self, r_type: RelocationType, place: u64) -> Option<u64> {
        match self {
            Self::X86_64 => None,
            Self::Aarch64 => aarch64::undefined_weak_target(r_type, place),
        }
    }

    /// The bytes of an instruction that does nothing on x86-64. The code of AArch64 is always aligned and needs none.
    pub(crate) fn code_filler(self) -> u8 {
        match self {
            Self::X86_64 => 0x90,
            Self::Aarch64 => 0,
        }
    }

    /// The byte between two functions: a trap on x86-64, and the undefined instruction 0 on AArch64.
    pub(crate) fn code_padding(self) -> u8 {
        match self {
            Self::X86_64 => 0xcc,
            Self::Aarch64 => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_pointers() {
        // 20 bytes aligned to 16 end 32 bytes after their start.
        assert_eq!(
            Machine::X86_64.tp_offset(0x1008, 0x1000, 20, 16) as i64,
            -24
        );
        assert_eq!(Machine::Aarch64.tp_offset(0x1008, 0x1000, 20, 16), 24);
        assert_eq!(Machine::Aarch64.tp_offset(0x1008, 0x1000, 20, 64), 72);
    }

    #[test]
    fn machines() {
        for machine in [Machine::X86_64, Machine::Aarch64] {
            assert_eq!(Machine::new(machine.elf()), Some(machine));
        }
        assert_eq!(Machine::new(elf::EM_RISCV), None);
    }
}
