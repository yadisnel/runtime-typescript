//! `RT_CORE` as an ELF thread-local of the initial-exec model, on Linux. The technique and the sequences are those of
//! the engine's `util/initial_exec_tls.rs`, which this crate cannot reach because it stands below the engine.

use crate::core_ctx::CoreContext;

// The variable: `.tbss`, all zero bits in every thread, which is the empty context (`Cell`s of zeros and nulls).
std::arch::global_asm!(
    ".pushsection .tbss.RT_CORE,\"awT\",%nobits",
    ".p2align {align}",
    ".globl RT_CORE",
    ".hidden RT_CORE",
    ".type RT_CORE,%object",
    ".size RT_CORE, {size}",
    "RT_CORE:",
    ".zero {size}",
    ".popsection",
    align = const align_of::<CoreContext>().trailing_zeros(),
    size = const size_of::<CoreContext>(),
);

/// The address of the calling thread's context; valid while the thread runs.
#[inline]
pub fn address() -> *const CoreContext {
    let at: usize;
    // SAFETY: reads the thread pointer and the GOT slot with the variable's offset from it, which the loader fills
    // before the program runs; writes only its output registers. Both are constant for the thread, hence `pure` and
    // `nomem`.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        std::arch::asm!(
            "mrs {tp}, tpidr_el0",
            "adrp {at}, :gottprel:RT_CORE",
            "ldr {at}, [{at}, #:gottprel_lo12:RT_CORE]",
            "add {at}, {at}, {tp}",
            tp = out(reg) _,
            at = out(reg) at,
            options(pure, nomem, nostack, preserves_flags),
        );
    }
    // SAFETY: as above, with the thread pointer at `%fs:0`; the addition writes the flags.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        std::arch::asm!(
            "mov {at}, qword ptr [rip + RT_CORE@GOTTPOFF]",
            "add {at}, qword ptr fs:[0]",
            at = out(reg) at,
            options(pure, nomem, nostack),
        );
    }
    std::ptr::with_exposed_provenance(at)
}
