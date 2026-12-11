//! The classic BPF program of `SO_ATTACH_REUSEPORT_CBPF` that steers a connection to the socket of the core whose CPU
//! received it (002 FR-011). The program loads the CPU (`SKF_AD_CPU`), returns the index of the core pinned to it, and
//! for a CPU of no core returns the CPU modulo the core count. Socket `k` of the group is core `k`'s, because each core
//! opens its socket in order. Building it needs no I/O; attaching it is the listener's.

/// One instruction of classic BPF (`struct sock_filter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SockFilter {
    /// The opcode.
    pub code: u16,
    /// The jump offset when the condition holds.
    pub jt: u8,
    /// The jump offset when it does not.
    pub jf: u8,
    /// The operand.
    pub k: u32,
}

/// The offset of the ancillary data of a socket filter (`SKF_AD_OFF`, -0x1000).
pub const SKF_AD_OFF: u32 = 0xffff_f000;
/// The ancillary field of the CPU that received the packet.
pub const SKF_AD_CPU: u32 = 36;
/// The most instructions a classic BPF program may have.
pub const BPF_MAXINSNS: usize = 4096;

/// `BPF_LD | BPF_W | BPF_ABS`
const LD_W_ABS: u16 = 0x20;
/// `BPF_JMP | BPF_JEQ | BPF_K`
const JEQ_K: u16 = 0x15;
/// `BPF_RET | BPF_K`
const RET_K: u16 = 0x06;
/// `BPF_ALU | BPF_MOD | BPF_K`
const MOD_K: u16 = 0x94;
/// `BPF_RET | BPF_A`
const RET_A: u16 = 0x16;

const fn insn(code: u16, jt: u8, jf: u8, k: u32) -> SockFilter {
    SockFilter { code, jt, jf, k }
}

/// The program for a group whose core `k` is pinned to `cpus[k]`: a table of CPUs when it fits in a program, and the
/// modulo for the rest. An empty group has no program.
#[must_use]
pub fn cpu_program(cpus: &[u32]) -> Vec<SockFilter> {
    let Ok(cores) = u32::try_from(cpus.len()) else {
        return Vec::new();
    };
    if cores == 0 {
        return Vec::new();
    }
    let mut program = vec![insn(LD_W_ABS, 0, 0, SKF_AD_OFF.wrapping_add(SKF_AD_CPU))];
    // One comparison and one return per core, between the load and the modulo.
    if 1 + 2 * cpus.len() + 2 <= BPF_MAXINSNS {
        for (core, &cpu) in (0u32..).zip(cpus) {
            program.push(insn(JEQ_K, 0, 1, cpu));
            program.push(insn(RET_K, 0, 0, core));
        }
    }
    program.push(insn(MOD_K, 0, 0, cores));
    program.push(insn(RET_A, 0, 0, 0));
    program
}
