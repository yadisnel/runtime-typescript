//! The relocations of x86-64 and their relaxations.
//!
//! The relaxations are supposed to be optional for the linker to do, but it turns out that libc in some cases won't work
//! unless they're performed. e.g. it uses GOT relocations in _start, which cannot work in a static-PIE binary because
//! dynamic relocations haven't yet been applied to the GOT yet.

use rt_object::elf::{self, RelocationType};

use crate::relocation::{
    AllowedRange, Place, Relaxation, RelocationKind, RelocationKindInfo, RelocationSize, Sign,
    Target,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RelaxationKind {
    /// Transforms a mov instruction that would have loaded an address to not use the GOT. The
    /// transformation will look like `mov *x(%rip), reg` -> `lea x(%rip), reg`.
    MovIndirectToLea,

    /// Transforms a mov instruction that would have loaded an absolute value to not use the GOT.
    /// The transformation will look like `mov *x(%rip), reg` ->  `mov x, reg`.
    MovIndirectToAbsolute,

    /// Transforms a mov instruction that would have loaded an absolute value to not use the GOT.
    /// The transformation will look like `mov *x(%rip), reg` ->  `mov x, reg`.
    RexMovIndirectToAbsolute,

    // Transforms an indirect add to an absolute add.
    RexAddIndirectToAbsolute,

    // Transforms an indirect sub to an absolute sub.
    RexSubIndirectToAbsolute,

    // Transforms an indirect cmp to an absolute cmp.
    RexCmpIndirectToAbsolute,

    /// Transform a call instruction like `call *x(%rip)` -> `call x(%rip)`.
    CallIndirectToRelative,

    /// Transform a jump instruction like `jmp *x(%rip)` -> `jmp x(%rip)`.
    JmpIndirectToRelative,

    /// Leave the instruction alone. Used when we only want to change the kind of relocation used.
    NoOp,

    /// Transform general dynamic (GD) into local exec.
    TlsGdToLocalExec,

    /// Transform local dynamic (LD) into local exec.
    TlsLdToLocalExec,

    /// Transform local dynamic (LD) into local exec when the subsequent instruction is an indirect
    /// call instruction.
    TlsLdToLocalExecNoPlt,

    /// Transform general dynamic (GD) into initial exec
    TlsGdToInitialExec,

    // Transform TLSDESC to local exec for a statically linked executables.
    TlsDescToLocalExec,

    // Transform TLSDESC to initial exec.
    TlsDescToInitialExec,

    /// Convert a TLSDESC_CALL to a no-op.
    SkipTlsDescCall,
}

impl RelaxationKind {
    /// Changes the instruction around the relocation, which `new_relaxation` checked that is in the section.
    pub(crate) fn apply(self, section_bytes: &mut [u8], offset: &mut usize, addend: &mut i64) {
        let at = *offset;
        match self {
            RelaxationKind::NoOp => {}
            RelaxationKind::MovIndirectToLea => {
                // Since the value is an address, we transform a PC-relative mov into a PC-relative
                // lea.
                section_bytes[at - 2] = 0x8d;
            }
            RelaxationKind::MovIndirectToAbsolute => {
                // Turn a PC-relative mov into an absolute mov.
                immediate(section_bytes, at, 0xc7, 0xc0);
                *addend = 0;
            }
            RelaxationKind::RexMovIndirectToAbsolute | RelaxationKind::TlsDescToLocalExec => {
                // Turn a PC-relative mov into an absolute mov.
                rex_immediate(section_bytes, at, 0xc7, 0xc0);
                *addend = 0;
            }
            RelaxationKind::RexAddIndirectToAbsolute => {
                rex_immediate(section_bytes, at, 0x81, 0xc0);
                *addend = 0;
            }
            RelaxationKind::RexSubIndirectToAbsolute => {
                // Turn a PC-relative sub into an absolute sub.
                rex_immediate(section_bytes, at, 0x81, 0xe8);
                *addend = 0;
            }
            RelaxationKind::RexCmpIndirectToAbsolute => {
                // Turn a PC-relative cmp into an absolute cmp.
                rex_immediate(section_bytes, at, 0x81, 0xf8);
                *addend = 0;
            }
            RelaxationKind::CallIndirectToRelative => {
                section_bytes[at - 2..at].copy_from_slice(&[0x67, 0xe8]);
            }
            RelaxationKind::JmpIndirectToRelative => {
                section_bytes[at - 2..at + 4].copy_from_slice(&[0xe9, 0, 0, 0, 0, 0x90]);
                *offset -= 1; // Instruction is 1 byte shorter
            }
            RelaxationKind::TlsGdToLocalExec => {
                section_bytes[at - 4..at + 8].copy_from_slice(&[
                    0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, // mov %fs:0,%rax
                    0x48, 0x8d, 0x80, // lea {offset}(%rax),%rax
                ]);
                *offset += 8;
                *addend = 0;
            }
            RelaxationKind::TlsGdToInitialExec => {
                section_bytes[at - 4..at + 8].copy_from_slice(&[
                    0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, // mov %fs:0,%rax
                    0x48, 0x03, 0x05, // add *x,%rax
                ]);
                *offset += 8;
            }
            RelaxationKind::TlsLdToLocalExec => {
                section_bytes[at - 3..at + 9].copy_from_slice(&[
                    // mov %fs:0,%rax
                    0x66, 0x66, 0x66, 0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0,
                ]);
            }
            RelaxationKind::TlsLdToLocalExecNoPlt => {
                section_bytes[at - 3..at + 10].copy_from_slice(&[
                    // mov %fs:0,%rax
                    0x66, 0x66, 0x66, 0x66, 0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0,
                ]);
            }
            RelaxationKind::TlsDescToInitialExec => {
                // Change LEA to MOV, preserving the prefix and addressing mode.
                section_bytes[at - 2] = 0x8b;
            }
            RelaxationKind::SkipTlsDescCall => {
                // xchg %ax,%ax
                section_bytes[at..at + 2].copy_from_slice(&[0x66, 0x90]);
            }
        }
    }

    /// The call to `__tls_get_addr` that follows disappears, and with it its relocation.
    #[must_use]
    pub(crate) fn skips_next_relocation(self) -> bool {
        matches!(
            self,
            RelaxationKind::TlsGdToInitialExec
                | RelaxationKind::TlsGdToLocalExec
                | RelaxationKind::TlsLdToLocalExec
                | RelaxationKind::TlsLdToLocalExecNoPlt
        )
    }
}

/// An instruction with an operand in memory becomes the one with an immediate operand.
fn immediate(section_bytes: &mut [u8], offset: usize, opcode: u8, mod_rm_base: u8) {
    section_bytes[offset - 2] = opcode;
    let mod_rm = &mut section_bytes[offset - 1];
    *mod_rm = (*mod_rm >> 3) & 0x7 | mod_rm_base;
}

fn rex_immediate(section_bytes: &mut [u8], offset: usize, opcode: u8, mod_rm_base: u8) {
    // Move the register extension bits from R to B.
    let rex = &mut section_bytes[offset - 3];
    *rex = (*rex & !4) | ((*rex & 4) >> 2);
    immediate(section_bytes, offset, opcode, mod_rm_base);
}

/// Returns the supplied x86-64 relocation as RelocationKindType. Returns `None` if the r_type isn't
/// recognised.
#[must_use]
pub(crate) const fn relocation_from_raw(r_type: RelocationType) -> Option<RelocationKindInfo> {
    let (kind, size, range) = match r_type {
        elf::R_X86_64_64 => (RelocationKind::Absolute, 8, signed(8)),
        elf::R_X86_64_PC32 => (RelocationKind::Relative, 4, signed(4)),
        elf::R_X86_64_PC64 => (RelocationKind::Relative, 8, signed(8)),
        elf::R_X86_64_PLT32 => (RelocationKind::PltRelative, 4, signed(4)),
        elf::R_X86_64_GOTPCREL | elf::R_X86_64_GOTPCRELX | elf::R_X86_64_REX_GOTPCRELX => {
            (RelocationKind::GotRelative, 4, signed(4))
        }
        elf::R_X86_64_32 => (
            RelocationKind::Absolute,
            4,
            AllowedRange::from_byte_size(4, Sign::Unsigned),
        ),
        elf::R_X86_64_32S => (RelocationKind::Absolute, 4, signed(4)),
        elf::R_X86_64_SIZE32 => (
            RelocationKind::SymbolSize,
            4,
            AllowedRange::from_byte_size(4, Sign::Unsigned),
        ),
        elf::R_X86_64_SIZE64 => (RelocationKind::SymbolSize, 8, signed(8)),
        elf::R_X86_64_TLSGD => (RelocationKind::TlsGd, 4, signed(4)),
        elf::R_X86_64_TLSLD => (RelocationKind::TlsLd, 4, signed(4)),
        elf::R_X86_64_DTPOFF32 => (RelocationKind::DtpOff, 4, signed(4)),
        elf::R_X86_64_DTPOFF64 => (RelocationKind::DtpOff, 8, signed(8)),
        elf::R_X86_64_GOTTPOFF => (RelocationKind::GotTpOff, 4, signed(4)),
        elf::R_X86_64_TPOFF32 => (RelocationKind::TpOff, 4, signed(4)),
        elf::R_X86_64_GOTPC32_TLSDESC => (RelocationKind::TlsDesc, 4, signed(4)),
        elf::R_X86_64_TLSDESC_CALL => (RelocationKind::TlsDescCall, 0, AllowedRange::no_check()),
        elf::R_X86_64_NONE => (RelocationKind::None, 0, AllowedRange::no_check()),
        _ => return None,
    };

    Some(RelocationKindInfo {
        kind,
        size: RelocationSize::ByteSize(size),
        page: false,
        range,
        alignment: 1,
    })
}

const fn signed(bytes: usize) -> AllowedRange {
    AllowedRange::from_byte_size(bytes, Sign::Signed)
}

macro_rules! rel_info_from_type {
    ($r_type:expr) => {
        const { relocation_from_raw($r_type).unwrap() }
    };
}

// https://en.wikipedia.org/wiki/REX_prefix

// 64-bit instruction REX encoding.
const REX_W: u8 = 0x48;
// 64-bit instruction REX encoding (extended registers used).
const REX_W_R: u8 = 0x4c;

/// The relaxation of a relocation of executable code, `None` when it is written as it is.
///
/// An absolute value fits in 32 bits: the linker only knows the 0 of a weak symbol without definition and the values of
/// `SHN_ABS` symbols, whose range the write checks.
#[must_use]
pub(crate) fn new_relaxation(
    place: &Place<'_>,
    target: Target,
) -> Option<Relaxation<RelaxationKind>> {
    let (kind, rel_info) = match place.r_type {
        elf::R_X86_64_REX_GOTPCRELX | elf::R_X86_64_GOTPCRELX | elf::R_X86_64_GOTPCREL => {
            got_relaxation(place, target)?
        }
        elf::R_X86_64_GOTTPOFF if !target.interposable => {
            let kind = match before(place, 3)? {
                // mov *x(%rip), reg
                [REX_W | REX_W_R, 0x8b, _] => RelaxationKind::RexMovIndirectToAbsolute,
                // add *x(%rip), reg
                [REX_W | REX_W_R, 0x03, _] => RelaxationKind::RexAddIndirectToAbsolute,
                _ => return None,
            };
            (kind, rel_info_from_type!(elf::R_X86_64_TPOFF32))
        }
        elf::R_X86_64_TLSGD => {
            if !is_general_dynamic(place) {
                return None;
            }
            if target.interposable {
                (
                    RelaxationKind::TlsGdToInitialExec,
                    rel_info_from_type!(elf::R_X86_64_GOTTPOFF),
                )
            } else {
                (
                    RelaxationKind::TlsGdToLocalExec,
                    rel_info_from_type!(elf::R_X86_64_TPOFF32),
                )
            }
        }
        elf::R_X86_64_TLSLD => (
            local_dynamic(place)?,
            rel_info_from_type!(elf::R_X86_64_NONE),
        ),
        elf::R_X86_64_GOTPC32_TLSDESC => {
            // Require a RIP-relative LEA with a REX.W prefix.
            match before(place, 3)? {
                [REX_W | REX_W_R, 0x8d, mod_rm] if mod_rm & 0xc7 == 0x05 => {}
                _ => return None,
            }
            if target.interposable {
                (
                    RelaxationKind::TlsDescToInitialExec,
                    rel_info_from_type!(elf::R_X86_64_GOTTPOFF),
                )
            } else {
                (
                    RelaxationKind::TlsDescToLocalExec,
                    rel_info_from_type!(elf::R_X86_64_TPOFF32),
                )
            }
        }
        elf::R_X86_64_TLSDESC_CALL => {
            after(place, 0, 2)?;
            (
                RelaxationKind::SkipTlsDescCall,
                rel_info_from_type!(elf::R_X86_64_NONE),
            )
        }
        // The code of the local dynamic model, now relative to the thread pointer.
        elf::R_X86_64_DTPOFF32 => {
            return Some(Relaxation {
                kind: RelaxationKind::NoOp,
                rel_info: rel_info_from_type!(elf::R_X86_64_TPOFF32),
            });
        }
        _ => return None,
    };
    Some(Relaxation { kind, rel_info })
}

/// The bytes before the relocation.
fn before<'a>(place: &Place<'a>, count: usize) -> Option<&'a [u8]> {
    place
        .section
        .get(place.offset.checked_sub(count)?..place.offset)
}

/// `count` bytes from the ones that are `skip` bytes after the start of the relocation.
fn after<'a>(place: &Place<'a>, skip: usize, count: usize) -> Option<&'a [u8]> {
    let start = place.offset.checked_add(skip)?;
    place.section.get(start..start.checked_add(count)?)
}

fn got_relaxation(
    place: &Place<'_>,
    target: Target,
) -> Option<(RelaxationKind, RelocationKindInfo)> {
    if target.interposable || place.addend != -4 {
        return None;
    }
    let has_rex = place.r_type != elf::R_X86_64_GOTPCRELX;
    if has_rex && !matches!(before(place, 3)?, [REX_W | REX_W_R, _, _]) {
        return None;
    }
    let kind = match (before(place, 2)?, target.absolute) {
        // mov *x(%rip), reg
        ([0x8b, _], false) => RelaxationKind::MovIndirectToLea,
        // An instruction without the X in its relocation is only known to be the one of the usual form.
        _ if place.r_type == elf::R_X86_64_GOTPCREL => return None,
        ([0x8b, _], true) if has_rex => RelaxationKind::RexMovIndirectToAbsolute,
        ([0x8b, _], true) => RelaxationKind::MovIndirectToAbsolute,
        // sub *x(%rip), reg
        ([0x2b, _], true) if has_rex => RelaxationKind::RexSubIndirectToAbsolute,
        // cmp *x(%rip), reg
        ([0x3b, _], true) if has_rex => RelaxationKind::RexCmpIndirectToAbsolute,
        // call *x(%rip)
        ([0xff, 0x15], false) if !has_rex => RelaxationKind::CallIndirectToRelative,
        // jmp *x(%rip)
        ([0xff, 0x25], false) if !has_rex => {
            after(place, 0, 4)?;
            RelaxationKind::JmpIndirectToRelative
        }
        _ => return None,
    };
    let rel_info = if !target.absolute {
        rel_info_from_type!(elf::R_X86_64_PC32)
    } else if has_rex {
        rel_info_from_type!(elf::R_X86_64_32S)
    } else {
        rel_info_from_type!(elf::R_X86_64_32)
    };
    Some((kind, rel_info))
}

/// The two forms of the general dynamic sequence.
fn is_general_dynamic(place: &Place<'_>) -> bool {
    // data16 lea 0x0(%rip),%rdi
    before(place, 4) == Some(&[0x66, REX_W, 0x8d, 0x3d])
        && after(place, 8, 4).is_some()
        && matches!(
            after(place, 4, 4),
            // data16 data16 rex.W call {relative function offset}
            Some(
                [0x66, 0x66, REX_W, 0xe8]
            // data16 rex.W call *__tls_get_addr@GOTPCREL(%rip)
                | [0x66, REX_W, 0xff, 0x15]
            )
        )
}

/// The two forms of the local dynamic sequence.
fn local_dynamic(place: &Place<'_>) -> Option<RelaxationKind> {
    // lea    0x0(%rip),%rdi
    if before(place, 3)? != [REX_W, 0x8d, 0x3d] {
        return None;
    }
    match after(place, 4, 5)? {
        // PC-relative direct call
        [0xe8, ..] => Some(RelaxationKind::TlsLdToLocalExec),
        // PC-relative indirect call
        [0xff, 0x15, ..] => {
            after(place, 4, 6)?;
            Some(RelaxationKind::TlsLdToLocalExecNoPlt)
        }
        _ => None,
    }
}

const PLT_ENTRY_TEMPLATE: [u8; 16] = [
    0xf3, 0x0f, 0x1e, 0xfa, // endbr64
    0xf2, 0xff, 0x25, 0x0, 0x0, 0x0, 0x0, // bnd jmp *{relative GOT address}(%rip)
    0x0f, 0x1f, 0x44, 0x0, 0x0, // nopl   0x0(%rax,%rax,1)
];

/// The entry at `plt_address` that jumps to the address in the GOT entry at `got_address`.
pub(crate) fn plt_entry(got_address: u64, plt_address: u64) -> Result<[u8; 16], String> {
    let mut entry = PLT_ENTRY_TEMPLATE;
    let offset = got_address.wrapping_sub(plt_address + 0xb);
    rel_info_from_type!(elf::R_X86_64_PC32).write_to_buffer(offset, &mut entry[7..11])?;
    Ok(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDRESS: Target = Target {
        interposable: false,
        absolute: false,
    };
    const ABSOLUTE: Target = Target {
        interposable: false,
        absolute: true,
    };
    const IMPORTED: Target = Target {
        interposable: true,
        absolute: false,
    };

    /// The code after the relaxation, where its relocation is and what it asks for.
    fn relaxed(
        r_type: RelocationType,
        code: &[u8],
        offset: usize,
        target: Target,
    ) -> Option<(Vec<u8>, usize, RelocationKind)> {
        let place = Place {
            r_type,
            section: code,
            offset,
            addend: -4,
        };
        let relaxation = new_relaxation(&place, target)?;
        let mut out = code.to_vec();
        let mut offset = offset;
        relaxation.kind.apply(&mut out, &mut offset, &mut -4);
        Some((out, offset, relaxation.rel_info.kind))
    }

    #[test]
    fn test_relaxation() {
        #[track_caller]
        fn check(
            relocation_kind: RelocationType,
            bytes_in: &[u8],
            address: &[u8],
            absolute: &[u8],
        ) {
            let end = bytes_in.len();
            let (out, ..) = relaxed(relocation_kind, bytes_in, end, ADDRESS)
                .expect("expected relaxation for an address");
            assert_eq!(
                out, address,
                "resolved: Expected {address:x?}, got {out:x?}"
            );
            let (out, ..) = relaxed(relocation_kind, bytes_in, end, ABSOLUTE)
                .expect("expected relaxation for an absolute value");
            assert_eq!(
                out, absolute,
                "unresolved: Expected {absolute:x?}, got {out:x?}"
            );
            assert_eq!(relaxed(relocation_kind, bytes_in, end, IMPORTED), None);
        }

        check(
            elf::R_X86_64_REX_GOTPCRELX,
            &[REX_W, 0x8b, 0x2d],
            &[REX_W, 0x8d, 0x2d],
            &[REX_W, 0xc7, 0xc5],
        );
        check(
            elf::R_X86_64_REX_GOTPCRELX,
            &[REX_W_R, 0x8b, 0x2d],
            &[REX_W_R, 0x8d, 0x2d],
            &[0x49, 0xc7, 0xc5],
        );
        check(
            elf::R_X86_64_GOTPCRELX,
            &[0x8b, 0x2d],
            &[0x8d, 0x2d],
            &[0xc7, 0xc5],
        );
    }

    #[test]
    fn instructions_that_read_the_got() {
        let rex = elf::R_X86_64_REX_GOTPCRELX;
        let code = |r_type, code: &[u8], offset, target| {
            relaxed(r_type, code, offset, target).map(|(code, offset, _)| (code, offset))
        };
        // cmp $0, %r8 and sub $0, %rax
        assert_eq!(
            code(rex, &[0x4c, 0x3b, 0x05], 3, ABSOLUTE),
            Some((vec![0x49, 0x81, 0xf8], 3))
        );
        assert_eq!(
            code(rex, &[0x48, 0x2b, 0x05], 3, ABSOLUTE),
            Some((vec![0x48, 0x81, 0xe8], 3))
        );
        assert_eq!(code(rex, &[0x48, 0x3b, 0x05], 3, ADDRESS), None);
        assert_eq!(code(rex, &[0x40, 0x8b, 0x05], 3, ADDRESS), None);

        let got = elf::R_X86_64_GOTPCREL;
        assert_eq!(
            code(got, &[0x48, 0x8b, 0x05], 3, ADDRESS),
            Some((vec![0x48, 0x8d, 0x05], 3))
        );
        assert_eq!(code(got, &[0x48, 0x8b, 0x05], 3, ABSOLUTE), None);
        assert_eq!(code(got, &[0x8b, 0x05], 2, ADDRESS), None);

        let call = elf::R_X86_64_GOTPCRELX;
        let jump = [0xff, 0x25, 0, 0, 0, 0];
        assert_eq!(
            code(call, &[0xff, 0x15], 2, ADDRESS),
            Some((vec![0x67, 0xe8], 2))
        );
        assert_eq!(
            code(call, &jump, 2, ADDRESS),
            Some((vec![0xe9, 0, 0, 0, 0, 0x90], 1))
        );
        assert_eq!(code(call, &jump[..4], 2, ADDRESS), None);
        assert_eq!(code(call, &[0xff, 0x15], 2, ABSOLUTE), None);
        let other_addend = Place {
            r_type: call,
            section: &jump,
            offset: 2,
            addend: 0,
        };
        assert_eq!(new_relaxation(&other_addend, ADDRESS), None);
    }

    #[test]
    fn general_and_local_dynamic() {
        let direct = [
            0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0, 0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0,
        ];
        let mut indirect = direct;
        indirect[8..12].copy_from_slice(&[0x66, 0x48, 0xff, 0x15]);
        let gd = elf::R_X86_64_TLSGD;
        for code in [direct, indirect] {
            let (out, offset, kind) = relaxed(gd, &code, 4, ADDRESS).expect("local exec");
            assert_eq!(out[9..12], [0x48, 0x8d, 0x80]);
            assert_eq!((offset, kind), (12, RelocationKind::TpOff));
            let (out, offset, kind) = relaxed(gd, &code, 4, IMPORTED).expect("initial exec");
            assert_eq!(out[9..12], [0x48, 0x03, 0x05]);
            assert_eq!((offset, kind), (12, RelocationKind::GotTpOff));
        }
        assert_eq!(relaxed(gd, &direct[..15], 4, ADDRESS), None);
        assert_eq!(relaxed(gd, &direct[1..], 3, ADDRESS), None);

        let ld = elf::R_X86_64_TLSLD;
        let direct = [0x48, 0x8d, 0x3d, 0, 0, 0, 0, 0xe8, 0, 0, 0, 0];
        let (out, ..) = relaxed(ld, &direct, 3, ADDRESS).expect("local exec");
        assert_eq!(
            out,
            [0x66, 0x66, 0x66, 0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0]
        );
        let indirect = [0x48, 0x8d, 0x3d, 0, 0, 0, 0, 0xff, 0x15, 0, 0, 0, 0];
        let (out, _, kind) = relaxed(ld, &indirect, 3, ADDRESS).expect("local exec");
        assert_eq!(out[..5], [0x66, 0x66, 0x66, 0x66, 0x64]);
        assert_eq!(kind, RelocationKind::None);
        assert_eq!(relaxed(ld, &indirect[..12], 3, ADDRESS), None);
        assert_eq!(relaxed(ld, &[0x90; 12], 3, ADDRESS), None);
        let mut other = direct;
        other[7] = 0x90;
        assert_eq!(relaxed(ld, &other, 3, ADDRESS), None);
        assert_eq!(
            relaxed(elf::R_X86_64_DTPOFF32, &[0; 4], 0, ADDRESS),
            Some((vec![0; 4], 0, RelocationKind::TpOff))
        );
        assert!(RelaxationKind::TlsLdToLocalExec.skips_next_relocation());
        assert!(!RelaxationKind::NoOp.skips_next_relocation());
    }

    #[test]
    fn initial_exec_and_descriptors() {
        let ie = elf::R_X86_64_GOTTPOFF;
        let (out, _, kind) = relaxed(ie, &[0x4c, 0x8b, 0x05], 3, ADDRESS).expect("local exec");
        assert_eq!(
            (&out[..], kind),
            (&[0x49, 0xc7, 0xc0][..], RelocationKind::TpOff)
        );
        let (out, ..) = relaxed(ie, &[0x48, 0x03, 0x05], 3, ADDRESS).expect("local exec");
        assert_eq!(out, [0x48, 0x81, 0xc0]);
        assert_eq!(relaxed(ie, &[0x48, 0x2b, 0x05], 3, ADDRESS), None);
        assert_eq!(relaxed(ie, &[0x48, 0x8b, 0x05], 3, IMPORTED), None);

        let descriptor = elf::R_X86_64_GOTPC32_TLSDESC;
        let lea = [0x48, 0x8d, 0x05];
        let (out, _, kind) = relaxed(descriptor, &lea, 3, ADDRESS).expect("local exec");
        assert_eq!(
            (&out[..], kind),
            (&[0x48, 0xc7, 0xc0][..], RelocationKind::TpOff)
        );
        let (out, _, kind) = relaxed(descriptor, &lea, 3, IMPORTED).expect("initial exec");
        assert_eq!(
            (&out[..], kind),
            (&[0x48, 0x8b, 0x05][..], RelocationKind::GotTpOff)
        );
        assert_eq!(relaxed(descriptor, &[0x48, 0x8d, 0x00], 3, ADDRESS), None);
        let call = elf::R_X86_64_TLSDESC_CALL;
        let (out, ..) = relaxed(call, &[0xff, 0x10], 0, ADDRESS).expect("no call");
        assert_eq!(out, [0x66, 0x90]);
        assert_eq!(relaxed(elf::R_X86_64_PC32, &[0; 4], 0, ADDRESS), None);
    }

    #[test]
    fn every_relocation_of_the_objects_of_rt() {
        for r_type in [
            elf::R_X86_64_64,
            elf::R_X86_64_PC64,
            elf::R_X86_64_PLT32,
            elf::R_X86_64_SIZE32,
            elf::R_X86_64_SIZE64,
            elf::R_X86_64_DTPOFF32,
            elf::R_X86_64_DTPOFF64,
            elf::R_X86_64_TLSGD,
            elf::R_X86_64_TLSLD,
            elf::R_X86_64_GOTPC32_TLSDESC,
            elf::R_X86_64_TLSDESC_CALL,
        ] {
            assert!(relocation_from_raw(r_type).is_some(), "{r_type:?}");
        }
        assert!(relocation_from_raw(RelocationType(0xffff)).is_none());
    }

    #[test]
    fn entries_of_the_plt() {
        let entry = plt_entry(0x3000, 0x1000).expect("a near GOT");
        assert_eq!(entry[7..11], 0x1ff5u32.to_le_bytes());
        assert!(plt_entry(1 << 40, 0).is_err());
    }
}
