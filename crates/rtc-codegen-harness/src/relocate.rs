//! The relocations of the objects of both architectures, applied for an address near the program.

use crate::elf::Relocation;

/// The bytes of a jump to an address outside the program.
pub(crate) const STUB_SIZE: usize = 16;

const X64_ABSOLUTE: u32 = 1;
const X64_RELATIVE: u32 = 2;
const X64_CALL: u32 = 4;
const X64_TLS_PAIR: u32 = 19;
const ARM64_ABSOLUTE: u32 = 257;
const ARM64_RELATIVE: u32 = 261;
const ARM64_RELATIVE_WIDE: u32 = 260;
const ARM64_PAGE: u32 = 275;
const ARM64_LOW: u32 = 277;
/// The loads and stores of a value of 1, 2, 4, 8 or 16 bytes, which take the low bits of its address in units of its size.
const ARM64_ACCESS: [u32; 5] = [278, 284, 285, 286, 299];
const ARM64_JUMP: u32 = 282;
const ARM64_CALL: u32 = 283;
const ARM64_TLS_PAGE: u32 = 562;
const ARM64_TLS_LOAD: u32 = 563;
const ARM64_TLS_ADD: u32 = 564;
const ARM64_TLS_CALL: u32 = 569;

/// `movz x0, #0`, `movk x0, #0, lsl #16` and `movk x0, #0, lsl #32`.
const MOVE: [u32; 3] = [0xD280_0000, 0xF2A0_0000, 0xF2C0_0000];

/// A jump to `function`.
pub(crate) fn stub(function: u64) -> [u8; STUB_SIZE] {
    let mut out = [0; STUB_SIZE];
    let code: &[u8] = if cfg!(target_arch = "x86_64") {
        // jmp [rip + 2]
        &[0xFF, 0x25, 2, 0, 0, 0]
    } else {
        // ldr x16, #8; br x16
        &[0x50, 0, 0, 0x58, 0, 0x02, 0x1F, 0xD6]
    };
    out[..code.len()].copy_from_slice(code);
    out[8..].copy_from_slice(&function.to_le_bytes());
    out
}

fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
    data[at..at + bytes.len()].copy_from_slice(bytes);
}

fn instruction(data: &[u8], at: usize) -> u32 {
    data[at..at + 4].iter().rev().fold(0, |value, byte| value << 8 | u32::from(*byte))
}

/// The low `bits` of a signed distance, which has to fit in them.
fn field(distance: i64, bits: u32) -> u32 {
    let limit = 1_i64 << (bits - 1);
    assert!((-limit..limit).contains(&distance), "the target of a relocation is too far");
    u32::try_from(distance & ((1 << bits) - 1)).expect("the bits of a field")
}

/// 16 bits of an address.
fn half(address: u64, at: u32) -> u32 {
    u32::try_from(address >> at & 0xFFFF).expect("16 bits")
}

/// Applies `relocation` to the section `data`, which goes to the address `place`.
///
/// # Panics
///
/// When the relocation is none of those the back ends use.
pub(crate) fn apply(data: &mut [u8], place: u64, relocation: &Relocation, symbol: u64) {
    let at = relocation.offset;
    let target = symbol.wrapping_add_signed(relocation.addend);
    let distance = target.wrapping_sub(place + at as u64).cast_signed();
    if cfg!(target_arch = "x86_64") {
        x64(data, relocation, target, distance);
        return;
    }
    if relocation.kind == ARM64_RELATIVE_WIDE {
        return put(data, at, &distance.to_le_bytes());
    }
    let old = if relocation.kind == ARM64_ABSOLUTE { 0 } else { instruction(data, at) };
    let new = match relocation.kind {
        ARM64_ABSOLUTE => return put(data, at, &target.to_le_bytes()),
        ARM64_RELATIVE => field(distance, 32),
        ARM64_PAGE => {
            let pages = (target >> 12).wrapping_sub((place + at as u64) >> 12).cast_signed();
            let pages = field(pages, 21);
            old | (pages & 3) << 29 | (pages >> 2) << 5
        }
        ARM64_LOW => old | half(target & 0xFFF, 0) << 10,
        ARM64_CALL | ARM64_JUMP => old | field(distance >> 2, 26),
        // The four instructions that ask for the address of a binding become three that have it, and the thread
        // pointer the code adds is zero.
        ARM64_TLS_PAGE => MOVE[0] | half(target, 0) << 5,
        ARM64_TLS_LOAD => MOVE[1] | half(target, 16) << 5,
        ARM64_TLS_ADD => MOVE[2] | half(target, 32) << 5,
        ARM64_TLS_CALL => NOP,
        kind if ARM64_ACCESS.contains(&kind) => {
            let shift = (0..).zip(ARM64_ACCESS).find(|(_, access)| *access == kind).map_or(0, |(shift, _)| shift);
            old | half((target & 0xFFF) >> shift, 0) << 10
        }
        kind => panic!("the relocation {kind} of aarch64 is not supported"),
    };
    put(data, at, &new.to_le_bytes());
}

/// Makes the thread pointer zero in the code of a section that adds it to the address of a binding.
pub(crate) fn forget_thread(data: &mut [u8], relocations: &[Relocation]) {
    /// `mrs x0, tpidr_el0`.
    const THREAD: u32 = 0xD53B_D040;
    if cfg!(target_arch = "x86_64") || !relocations.iter().any(|relocation| relocation.kind == ARM64_TLS_CALL) {
        return;
    }
    for at in (0..data.len() & !3).step_by(4) {
        let found = instruction(data, at);
        if found & !0x1F == THREAD {
            put(data, at, &(MOVE[0] | found & 0x1F).to_le_bytes());
        }
    }
}

/// `nop` of aarch64.
const NOP: u32 = 0xD503_201F;

fn x64(data: &mut [u8], relocation: &Relocation, target: u64, distance: i64) {
    let at = relocation.offset;
    match relocation.kind {
        X64_ABSOLUTE => put(data, at, &target.to_le_bytes()),
        X64_RELATIVE | X64_CALL => put(data, at, &field(distance, 32).to_le_bytes()),
        // `data16 lea x@tlsgd(%rip), %rdi` and the call after it, 16 bytes in all, become `movabs $x, %rax`,
        // `nop` and `test $y, %eax`. The call has its own relocation, which comes later and writes `y`.
        X64_TLS_PAIR => {
            let binding = target.wrapping_sub_signed(relocation.addend);
            put(data, at - 4, &[0x48, 0xB8]);
            put(data, at - 2, &binding.to_le_bytes());
            put(data, at + 6, &[0x90, 0xA9]);
        }
        kind => panic!("the relocation {kind} of x86_64 is not supported"),
    }
}
