//! The relocations of AArch64 and their relaxations.

use rt_object::elf::{self, RelocationType};

use crate::bits::BitExtraction as _;
use crate::relocation::{
    AllowedRange, PAGE_MASK_4KB, Place, Relaxation, RelocationKind, RelocationKindInfo,
    RelocationSize, SIZE_4KB, Sign, Target,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RelaxationKind {
    /// Replace with nop
    ReplaceWithNop,

    /// Replace with movz x0 lsl #16
    MovzX0Lsl16,

    /// Replace with movk x0
    MovkX0,

    /// Replace with movz xn lsl #16
    MovzXnLsl16,

    /// Replace with movk xn
    MovkXn,

    /// Replace with adrp x0
    AdrpX0,

    /// Replace with ldr x0
    LdrX0,
}

impl RelaxationKind {
    /// Changes the instruction at `offset`.
    pub(crate) fn apply(self, section_bytes: &mut [u8], offset: usize) {
        let instruction = &mut section_bytes[offset..offset + 4];
        let reg = instruction[0] & 0x1f;
        let bytes = match self {
            // nop
            RelaxationKind::ReplaceWithNop => [0x1f, 0x20, 0x03, 0xd5],
            // movz x0, ${offset}, lsl #16
            RelaxationKind::MovzX0Lsl16 => [0x0, 0x0, 0xa0, 0xd2],
            // movk x0, ${offset}
            RelaxationKind::MovkX0 => [0x0, 0x0, 0x80, 0xf2],
            // movz x{reg}, ${offset}, lsl #16
            RelaxationKind::MovzXnLsl16 => [reg, 0x0, 0xa0, 0xd2],
            // movk x{reg}, ${offset}
            RelaxationKind::MovkXn => [reg, 0x0, 0x80, 0xf2],
            // adrp x0 {addr}
            RelaxationKind::AdrpX0 => [0x0, 0x0, 0x0, 0x90],
            // ldr x0, [x0, {addr}]
            RelaxationKind::LdrX0 => [0x0, 0x0, 0x40, 0xf9],
        };
        instruction.copy_from_slice(&bytes);
    }
}

const fn bytes(size: u8, range: AllowedRange) -> (RelocationSize, bool, AllowedRange, u8) {
    (RelocationSize::ByteSize(size), false, range, 1)
}

/// The low part of an address, whose first `start` bits are zero.
const fn low_part(
    start: u8,
    instruction: AArch64Instruction,
) -> (RelocationSize, bool, AllowedRange, u8) {
    (
        RelocationSize::bit_mask_aarch64(start, 12, instruction),
        false,
        AllowedRange::no_check(),
        1 << start,
    )
}

/// The distance in pages of `adrp`.
const PAGE: (RelocationSize, bool, AllowedRange, u8) = (
    RelocationSize::bit_mask_aarch64(12, 33, AArch64Instruction::Adr),
    true,
    AllowedRange::from_bit_size(33, Sign::Signed),
    1,
);

/// The distance of a branch or of a load, in instructions.
const fn words(
    end: u8,
    instruction: AArch64Instruction,
) -> (RelocationSize, bool, AllowedRange, u8) {
    (
        RelocationSize::bit_mask_aarch64(2, end, instruction),
        false,
        AllowedRange::from_bit_size(end as usize, Sign::Signed),
        4,
    )
}

/// The relocations of the objects that rt links. The numbers of the sections are the ones of
/// <https://github.com/ARM-software/abi-aa/blob/main/aaelf64/aaelf64.rst>.
#[must_use]
pub(crate) const fn relocation_type_from_raw(r_type: RelocationType) -> Option<RelocationKindInfo> {
    let (kind, (size, page, range, alignment)) = match r_type {
        // 5.7.4   Static miscellaneous relocations
        elf::R_AARCH64_NONE => (RelocationKind::None, bytes(0, AllowedRange::no_check())),

        // 5.7.5   Static Data relocations
        elf::R_AARCH64_ABS64 => (RelocationKind::Absolute, bytes(8, AllowedRange::no_check())),
        // Can represent signed or unsigned value.
        elf::R_AARCH64_ABS32 => (RelocationKind::Absolute, bytes(4, WORD)),
        elf::R_AARCH64_ABS16 => (RelocationKind::Absolute, bytes(2, HALF)),
        elf::R_AARCH64_PREL64 => (RelocationKind::Relative, bytes(8, AllowedRange::no_check())),
        elf::R_AARCH64_PREL32 => (RelocationKind::Relative, bytes(4, WORD)),
        elf::R_AARCH64_PREL16 => (RelocationKind::Relative, bytes(2, HALF)),
        elf::R_AARCH64_PLT32 => (
            RelocationKind::PltRelative,
            bytes(4, AllowedRange::from_bit_size(32, Sign::Signed)),
        ),

        // 5.7.6   Static AArch64 relocations
        // Relocations to generate 19, 21 and 33 bit PC-relative addresses
        elf::R_AARCH64_LD_PREL_LO19 => {
            (RelocationKind::Relative, words(21, AArch64Instruction::Ldr))
        }
        elf::R_AARCH64_ADR_PREL_LO21 => (
            RelocationKind::Relative,
            (
                RelocationSize::bit_mask_aarch64(0, 21, AArch64Instruction::Adr),
                false,
                AllowedRange::from_bit_size(21, Sign::Signed),
                1,
            ),
        ),
        elf::R_AARCH64_ADR_PREL_PG_HI21 => (RelocationKind::Relative, PAGE),
        elf::R_AARCH64_ADD_ABS_LO12_NC => (
            RelocationKind::AbsoluteLowPart,
            low_part(0, AArch64Instruction::Add),
        ),
        elf::R_AARCH64_LDST8_ABS_LO12_NC => (
            RelocationKind::AbsoluteLowPart,
            low_part(0, AArch64Instruction::LdSt),
        ),
        elf::R_AARCH64_LDST16_ABS_LO12_NC => (
            RelocationKind::AbsoluteLowPart,
            low_part(1, AArch64Instruction::LdSt),
        ),
        elf::R_AARCH64_LDST32_ABS_LO12_NC => (
            RelocationKind::AbsoluteLowPart,
            low_part(2, AArch64Instruction::LdSt),
        ),
        elf::R_AARCH64_LDST64_ABS_LO12_NC => (
            RelocationKind::AbsoluteLowPart,
            low_part(3, AArch64Instruction::LdSt),
        ),
        elf::R_AARCH64_LDST128_ABS_LO12_NC => (
            RelocationKind::AbsoluteLowPart,
            low_part(4, AArch64Instruction::LdSt),
        ),

        // Relocations for control-flow instructions - all offsets are a multiple of 4
        elf::R_AARCH64_TSTBR14 => (
            RelocationKind::Relative,
            words(16, AArch64Instruction::TstBr),
        ),
        elf::R_AARCH64_CONDBR19 => (
            RelocationKind::Relative,
            words(21, AArch64Instruction::Bcond),
        ),
        elf::R_AARCH64_JUMP26 | elf::R_AARCH64_CALL26 => (
            RelocationKind::PltRelative,
            words(28, AArch64Instruction::JumpCall),
        ),

        // GOT-relative data relocations
        elf::R_AARCH64_GOTPCREL32 => (
            RelocationKind::GotRelative,
            bytes(4, AllowedRange::from_bit_size(32, Sign::Signed)),
        ),
        elf::R_AARCH64_ADR_GOT_PAGE => (RelocationKind::GotRelative, PAGE),
        elf::R_AARCH64_LD64_GOT_LO12_NC => {
            (RelocationKind::Got, low_part(3, AArch64Instruction::LdSt))
        }

        // 5.7.11.3   Initial Exec thread-local storage model
        elf::R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21 => (RelocationKind::GotTpOff, PAGE),
        elf::R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC => (
            RelocationKind::GotTpOffGot,
            low_part(3, AArch64Instruction::LdSt),
        ),

        // 5.7.11.4   Local Exec thread-local storage model
        elf::R_AARCH64_TLSLE_MOVW_TPREL_G1 => (
            RelocationKind::TpOff,
            (
                RelocationSize::bit_mask_aarch64(16, 32, AArch64Instruction::Movnz),
                false,
                AllowedRange::from_bit_size(33, Sign::Signed),
                1,
            ),
        ),
        elf::R_AARCH64_TLSLE_MOVW_TPREL_G0_NC => (
            RelocationKind::TpOff,
            (
                RelocationSize::bit_mask_aarch64(0, 16, AArch64Instruction::Movkz),
                false,
                AllowedRange::no_check(),
                1,
            ),
        ),
        elf::R_AARCH64_TLSLE_ADD_TPREL_HI12 => (
            RelocationKind::TpOff,
            (
                RelocationSize::bit_mask_aarch64(12, 24, AArch64Instruction::Add),
                false,
                AllowedRange::from_bit_size(24, Sign::Unsigned),
                1,
            ),
        ),
        elf::R_AARCH64_TLSLE_ADD_TPREL_LO12 => (
            RelocationKind::TpOff,
            (
                RelocationSize::bit_mask_aarch64(0, 12, AArch64Instruction::Add),
                false,
                AllowedRange::from_bit_size(12, Sign::Unsigned),
                1,
            ),
        ),
        elf::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC => {
            (RelocationKind::TpOff, low_part(0, AArch64Instruction::Add))
        }

        // 5.7.11.5 Thread-local storage descriptors
        elf::R_AARCH64_TLSDESC_ADR_PAGE21 => (RelocationKind::TlsDesc, PAGE),
        elf::R_AARCH64_TLSDESC_LD64_LO12 => (
            RelocationKind::TlsDescGot,
            low_part(3, AArch64Instruction::LdSt),
        ),
        elf::R_AARCH64_TLSDESC_ADD_LO12 => (
            RelocationKind::TlsDescGot,
            low_part(0, AArch64Instruction::Add),
        ),
        elf::R_AARCH64_TLSDESC_CALL => (
            RelocationKind::TlsDescCall,
            bytes(0, AllowedRange::no_check()),
        ),

        _ => return None,
    };

    Some(RelocationKindInfo {
        kind,
        size,
        page,
        range,
        alignment,
    })
}

const WORD: AllowedRange = AllowedRange::new(-(2i64.pow(31)), 2i64.pow(32));
const HALF: AllowedRange = AllowedRange::new(-(2i64.pow(15)), 2i64.pow(16));

macro_rules! rel_info_from_type {
    ($r_type:expr) => {
        const { relocation_type_from_raw($r_type).unwrap() }
    };
}

/// The relaxation of a relocation of executable code, `None` when it is written as it is.
///
/// The TLS ones are what makes a static executable possible: it has no `__tls_get_addr` and no descriptors.
#[must_use]
pub(crate) fn new_relaxation(
    place: &Place<'_>,
    target: Target,
) -> Option<Relaxation<RelaxationKind>> {
    // The instruction is in the section.
    place
        .section
        .get(place.offset..place.offset.checked_add(4)?)?;
    let (kind, rel_info) = match place.r_type {
        // Relax TLSDESC to local exec or to initial exec
        elf::R_AARCH64_TLSDESC_ADR_PAGE21 | elf::R_AARCH64_TLSDESC_LD64_LO12 => (
            RelaxationKind::ReplaceWithNop,
            rel_info_from_type!(elf::R_AARCH64_NONE),
        ),
        elf::R_AARCH64_TLSDESC_ADD_LO12 if !target.interposable => (
            RelaxationKind::MovzX0Lsl16,
            rel_info_from_type!(elf::R_AARCH64_TLSLE_MOVW_TPREL_G1),
        ),
        elf::R_AARCH64_TLSDESC_CALL if !target.interposable => (
            RelaxationKind::MovkX0,
            rel_info_from_type!(elf::R_AARCH64_TLSLE_MOVW_TPREL_G0_NC),
        ),
        elf::R_AARCH64_TLSDESC_ADD_LO12 => (
            RelaxationKind::AdrpX0,
            rel_info_from_type!(elf::R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21),
        ),
        elf::R_AARCH64_TLSDESC_CALL => (
            RelaxationKind::LdrX0,
            rel_info_from_type!(elf::R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC),
        ),

        // Relax initial exec to local exec
        elf::R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21 if !target.interposable => (
            RelaxationKind::MovzXnLsl16,
            rel_info_from_type!(elf::R_AARCH64_TLSLE_MOVW_TPREL_G1),
        ),
        elf::R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC if !target.interposable => (
            RelaxationKind::MovkXn,
            rel_info_from_type!(elf::R_AARCH64_TLSLE_MOVW_TPREL_G0_NC),
        ),
        _ => return None,
    };
    Some(Relaxation { kind, rel_info })
}

/// The value that a relocation relative to `place` takes for a weak symbol without definition: a branch goes to the next
/// instruction, and an address is the one of the place.
#[must_use]
pub(crate) fn undefined_weak_target(r_type: RelocationType, place: u64) -> Option<u64> {
    match r_type {
        elf::R_AARCH64_CALL26
        | elf::R_AARCH64_CONDBR19
        | elf::R_AARCH64_JUMP26
        | elf::R_AARCH64_TSTBR14 => Some(place.wrapping_add(4)),
        elf::R_AARCH64_PREL16
        | elf::R_AARCH64_PREL32
        | elf::R_AARCH64_PREL64
        | elf::R_AARCH64_ADR_PREL_LO21
        | elf::R_AARCH64_ADR_PREL_PG_HI21
        | elf::R_AARCH64_LD_PREL_LO19
        | elf::R_AARCH64_PLT32 => Some(place),
        _ => None,
    }
}

const PLT_ENTRY_TEMPLATE: [u8; 16] = [
    0x10, 0x00, 0x00, 0x90, // adrp x16, page(&(.got.plt[n]))
    0x11, 0x02, 0x40, 0xf9, // ldr x17, [x16, offset(&(.got.plt[n]))]
    0x20, 0x02, 0x1f, 0xd6, // br x17
    0x1f, 0x20, 0x03, 0xd5, // nop
];

/// The entry at `plt_address` that jumps to the address in the GOT entry at `got_address`.
pub(crate) fn plt_entry(got_address: u64, plt_address: u64) -> Result<[u8; 16], String> {
    let mut entry = PLT_ENTRY_TEMPLATE;
    let pages = (got_address & !PAGE_MASK_4KB).wrapping_sub(plt_address & !PAGE_MASK_4KB);
    rel_info_from_type!(elf::R_AARCH64_ADR_GOT_PAGE).write_to_buffer(pages, &mut entry[..4])?;
    rel_info_from_type!(elf::R_AARCH64_LD64_GOT_LO12_NC)
        .write_to_buffer(got_address, &mut entry[4..8])?;
    Ok(entry)
}

/// The start of the page of an address.
pub(crate) fn page(address: u64) -> u64 {
    address / SIZE_4KB * SIZE_4KB
}

#[derive(Clone, Debug, Copy, PartialEq, Eq)]
pub(crate) enum AArch64Instruction {
    Adr,
    Movkz,
    Movnz,
    Ldr,
    Add,
    LdSt,
    TstBr,
    Bcond,
    JumpCall,
}

impl AArch64Instruction {
    // Encode computed relocation value and store it based on the encoding of an instruction.
    // Each instruction links to a chapter in the Arm Architecture Reference Manual for A-profile
    // architecture manual: https://developer.arm.com/documentation/ddi0487/latest/
    pub(crate) fn write_to_value(self, extracted_value: u64, negative: bool, dest: &mut [u8]) {
        let mut instruction = [0; 4];
        instruction.copy_from_slice(dest);
        let mut instruction = u32::from_le_bytes(instruction);
        match self {
            // C6.2.13
            AArch64Instruction::Adr => {
                instruction |= ((extracted_value.extract_bit_range(0..2) as u32) << 29)
                    | ((extracted_value.extract_bit_range(2..32) as u32) << 5);
            }
            // C6.2.253, C6.2.254
            AArch64Instruction::Movnz => {
                // Clear all bits except rd[4:0] and hw[22:21]
                instruction &= 0x0060_001F;
                let value = if negative {
                    // MOVN opcode: sf=1, opc=00, fixed=100101
                    instruction |= 0x9280_0000;
                    !extracted_value
                } else {
                    // MOVZ opcode: sf=1, opc=10, fixed=100101
                    instruction |= 0xd280_0000;
                    extracted_value
                };
                instruction |= (value.extract_bit_range(0..16) as u32) << 5;
            }
            // C6.2.252, C6.2.254
            AArch64Instruction::Movkz
            // C6.2.192
            | AArch64Instruction::Ldr
            // C6.2.438
            | AArch64Instruction::TstBr
            // C6.2.34
            | AArch64Instruction::Bcond => {
                instruction |= (extracted_value as u32) << 5;
            }
            // C6.2.5
            AArch64Instruction::Add
            // C7.2.208, C6.2.383
            | AArch64Instruction::LdSt => {
                instruction |= (extracted_value as u32) << 10;
            }
            // C6.2.33
            AArch64Instruction::JumpCall => {
                instruction |= extracted_value as u32;
            }
        }
        dest.copy_from_slice(&instruction.to_le_bytes());
    }
}

// Two words at TP are reserved by the arch.
pub(crate) const TLS_TCB_SIZE: u64 = 2 * 8;

#[cfg(test)]
mod tests {
    use super::*;

    /// The instruction after the relocation.
    fn written(r_type: RelocationType, instruction: u32, value: u64) -> Result<u32, String> {
        let mut bytes = instruction.to_le_bytes();
        relocation_type_from_raw(r_type)
            .expect("a supported relocation")
            .write_to_buffer(value, &mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    /// The encodings of `llvm-mc` for each instruction.
    #[test]
    fn instructions() {
        let back = |bytes: i64| bytes as u64;
        for (r_type, instruction, value, expected) in [
            // adr x3, #-4
            (
                elf::R_AARCH64_ADR_PREL_LO21,
                0x1000_0003,
                back(-4),
                0x10ff_ffe3,
            ),
            // adrp x3, #0x5000
            (
                elf::R_AARCH64_ADR_PREL_PG_HI21,
                0x9000_0003,
                0x5000,
                0xb000_0023,
            ),
            // add x0, x1, #0xabc
            (
                elf::R_AARCH64_ADD_ABS_LO12_NC,
                0x9100_0020,
                0x1abc,
                0x912a_f020,
            ),
            // ldr x0, [x1, #0x7f8]
            (
                elf::R_AARCH64_LDST64_ABS_LO12_NC,
                0xf940_0020,
                0x37f8,
                0xf943_fc20,
            ),
            // ldr q0, [x1, #0x10]
            (
                elf::R_AARCH64_LDST128_ABS_LO12_NC,
                0x3dc0_0020,
                0x10,
                0x3dc0_0420,
            ),
            // ldr x0, #8
            (elf::R_AARCH64_LD_PREL_LO19, 0x5800_0000, 8, 0x5800_0040),
            // tbz x0, #0, #-4
            (elf::R_AARCH64_TSTBR14, 0x3600_0000, back(-4), 0x3607_ffe0),
            // b.eq #8
            (elf::R_AARCH64_CONDBR19, 0x5400_0000, 8, 0x5400_0040),
            // bl #-4
            (elf::R_AARCH64_CALL26, 0x9400_0000, back(-4), 0x97ff_ffff),
            // movz x0, #1, lsl #16
            (
                elf::R_AARCH64_TLSLE_MOVW_TPREL_G1,
                0xd2a0_0000,
                0x1_2345,
                0xd2a0_0020,
            ),
            // movn x0, #0, lsl #16
            (
                elf::R_AARCH64_TLSLE_MOVW_TPREL_G1,
                0xd2a0_0000,
                back(-1),
                0x92a0_0000,
            ),
            // movk x0, #0x2345
            (
                elf::R_AARCH64_TLSLE_MOVW_TPREL_G0_NC,
                0xf280_0000,
                0x1_2345,
                0xf284_68a0,
            ),
            // add x0, x0, #1, lsl #12
            (
                elf::R_AARCH64_TLSLE_ADD_TPREL_HI12,
                0x9140_0000,
                0x1010,
                0x9140_0400,
            ),
        ] {
            assert_eq!(
                written(r_type, instruction, value),
                Ok(expected),
                "{r_type:?}"
            );
        }
    }

    #[test]
    fn limits() {
        assert!(written(elf::R_AARCH64_CALL26, 0, 1 << 27).is_err());
        assert!(written(elf::R_AARCH64_CALL26, 0, 2).is_err());
        assert!(written(elf::R_AARCH64_LDST128_ABS_LO12_NC, 0, 8).is_err());
        assert!(written(elf::R_AARCH64_ABS32, 0, u64::from(u32::MAX)).is_ok());
        assert!(written(elf::R_AARCH64_ABS32, 0, 1 << 32).is_err());
        assert!(written(elf::R_AARCH64_TLSLE_ADD_TPREL_LO12, 0, 1 << 12).is_err());
    }

    #[test]
    fn every_relocation_of_the_objects_of_rt() {
        for r_type in [
            elf::R_AARCH64_NONE,
            elf::R_AARCH64_ABS64,
            elf::R_AARCH64_ABS32,
            elf::R_AARCH64_ABS16,
            elf::R_AARCH64_PREL64,
            elf::R_AARCH64_PREL32,
            elf::R_AARCH64_PREL16,
            elf::R_AARCH64_PLT32,
            elf::R_AARCH64_LDST8_ABS_LO12_NC,
            elf::R_AARCH64_LDST16_ABS_LO12_NC,
            elf::R_AARCH64_LDST32_ABS_LO12_NC,
            elf::R_AARCH64_JUMP26,
            elf::R_AARCH64_GOTPCREL32,
            elf::R_AARCH64_ADR_GOT_PAGE,
            elf::R_AARCH64_LD64_GOT_LO12_NC,
            elf::R_AARCH64_TLSLE_ADD_TPREL_LO12_NC,
            elf::R_AARCH64_TLSDESC_ADR_PAGE21,
            elf::R_AARCH64_TLSDESC_LD64_LO12,
        ] {
            assert!(relocation_type_from_raw(r_type).is_some(), "{r_type:?}");
        }
        assert!(relocation_type_from_raw(RelocationType(0xffff)).is_none());
    }

    /// The instructions of a TLS access after its relaxation.
    fn relaxed(accesses: &[(RelocationType, u32)], interposable: bool) -> Vec<u32> {
        let target = Target {
            interposable,
            absolute: false,
        };
        accesses
            .iter()
            .map(|&(r_type, instruction)| {
                let mut section = instruction.to_le_bytes();
                let place = Place {
                    r_type,
                    section: &section,
                    offset: 0,
                    addend: 0,
                };
                if let Some(relaxation) = new_relaxation(&place, target) {
                    relaxation.kind.apply(&mut section, 0);
                }
                u32::from_le_bytes(section)
            })
            .collect()
    }

    #[test]
    fn thread_local_storage() {
        const NOP: u32 = 0xd503_201f;
        let descriptor = [
            (elf::R_AARCH64_TLSDESC_ADR_PAGE21, 0x9000_0000),
            (elf::R_AARCH64_TLSDESC_LD64_LO12, 0xf940_0001),
            (elf::R_AARCH64_TLSDESC_ADD_LO12, 0x9100_0000),
            (elf::R_AARCH64_TLSDESC_CALL, 0xd63f_0020),
        ];
        // movz x0, #0, lsl #16; movk x0, #0
        assert_eq!(
            relaxed(&descriptor, false),
            [NOP, NOP, 0xd2a0_0000, 0xf280_0000]
        );
        // adrp x0, 0; ldr x0, [x0]
        assert_eq!(
            relaxed(&descriptor, true),
            [NOP, NOP, 0x9000_0000, 0xf940_0000]
        );
        let initial = [
            (elf::R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0x9000_0008),
            (elf::R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0xf940_0108),
        ];
        assert_eq!(relaxed(&initial, false), [0xd2a0_0008, 0xf280_0008]);
        assert_eq!(relaxed(&initial, true), [0x9000_0008, 0xf940_0108]);
    }

    #[test]
    fn weak_symbols_without_definition() {
        assert_eq!(undefined_weak_target(elf::R_AARCH64_CALL26, 16), Some(20));
        assert_eq!(undefined_weak_target(elf::R_AARCH64_PREL32, 16), Some(16));
        assert_eq!(undefined_weak_target(elf::R_AARCH64_ABS64, 16), None);
    }

    #[test]
    fn entries_of_the_plt() {
        let entry = plt_entry(0x1_2348, 0x1_0010).expect("a near GOT");
        // adrp x16, #0x2000; ldr x17, [x16, #0x348]
        assert_eq!(entry[..4], 0xd000_0010u32.to_le_bytes());
        assert_eq!(entry[4..8], 0xf941_a611u32.to_le_bytes());
        assert!(plt_entry(1 << 40, 0).is_err());
        assert_eq!(page(0x1_2348), 0x1_2000);
    }
}
