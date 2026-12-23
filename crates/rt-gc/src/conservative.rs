//! The conservative scan (FR-004): every aligned word of a range of memory that points into an object of the heap
//! keeps that object alive. The stack of the running code is read with the registers a call preserves, which may hold
//! the only pointer to an object.

use crate::mark::Marker;
use crate::space::Space;

const WORD: usize = size_of::<usize>();

/// Marks the objects that the words from `start` up to `end` point into.
///
/// # Safety
///
/// The aligned words of the range are readable memory of this thread.
pub(crate) unsafe fn mark_words(marker: &mut Marker, space: &Space, start: *const u8, end: *const u8) {
    let mut at = start.map_addr(|a| a.next_multiple_of(WORD));
    while at.addr() + WORD <= end.addr() {
        // SAFETY: the caller's contract. The read is volatile because a stack slot may belong to a variable of another
        // function, about which the compiler must assume nothing.
        let word = unsafe { at.cast::<std::ffi::c_void>().cast::<usize>().read_volatile() };
        marker.mark_ambiguous(space, word);
        at = at.wrapping_add(WORD);
    }
}

/// The registers that a call preserves: `x19` to `x29` on arm64; `rbx`, `rbp` and `r12` to `r15` on x86-64.
pub(crate) type Registers = [usize; 12];

/// Copies the registers a call preserves into `$registers`, a variable of the function that uses the macro, and gives its
/// stack pointer. Under Miri, which runs no assembly, no stack is read.
macro_rules! save_registers {
    ($registers:ident) => {{
        #[cfg(miri)]
        let here = usize::MAX;
        #[cfg(not(miri))]
        let here: usize;
        // SAFETY: stores registers into the 12 words of the variable and reads the stack pointer; changes nothing else.
        #[cfg(all(target_arch = "aarch64", not(miri)))]
        unsafe {
            std::arch::asm!(
                "stp x19, x20, [{to}]",
                "stp x21, x22, [{to}, #16]",
                "stp x23, x24, [{to}, #32]",
                "stp x25, x26, [{to}, #48]",
                "stp x27, x28, [{to}, #64]",
                "str x29, [{to}, #80]",
                "mov {here}, sp",
                to = in(reg) $registers.as_mut_ptr(),
                here = lateout(reg) here,
                options(nostack, preserves_flags),
            );
        }
        // SAFETY: as above.
        #[cfg(all(target_arch = "x86_64", not(miri)))]
        unsafe {
            std::arch::asm!(
                "mov [{to}], rbx",
                "mov [{to} + 8], rbp",
                "mov [{to} + 16], r12",
                "mov [{to} + 24], r13",
                "mov [{to} + 32], r14",
                "mov [{to} + 40], r15",
                "mov {here}, rsp",
                to = in(reg) $registers.as_mut_ptr(),
                here = lateout(reg) here,
                options(nostack, preserves_flags),
            );
        }
        here
    }};
}
pub(crate) use save_registers;

/// Marks what the stack in use points into: from the stack pointer, whose frame gets a copy of the registers a call
/// preserves, up to `base`, the highest address of the stack. A null `base` means that nobody said where the stack is,
/// and then only the handles and the root sources keep objects alive.
#[cfg(not(miri))]
#[inline(never)]
pub(crate) fn mark_stack(marker: &mut Marker, space: &Space, base: *const u8) {
    let mut registers = Registers::default();
    let here = save_registers!(registers);
    if here < base.addr() {
        // SAFETY: from the stack pointer up to the base of the same stack, all of it is mapped and in use.
        unsafe { mark_words(marker, space, base.with_addr(here), base) };
    }
    std::hint::black_box(&registers);
}

/// Miri gives no access to the stack of its caller, so its tests hold their objects with handles.
#[cfg(miri)]
pub(crate) fn mark_stack(_marker: &mut Marker, _space: &Space, _base: *const u8) {}
