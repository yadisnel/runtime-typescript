//! The stack of an error (005 FR-007): the return addresses of the calls that made it, found by walking the frame
//! pointers, with which every rt executable is built.

use std::ptr::NonNull;

use rt_gc::object::kind;
use rt_gc::{Heap, core_ctx};

/// The frames an error keeps while `Error.stackTraceLimit` is not set.
pub const DEFAULT_LIMIT: usize = 32;

/// The start of the object with the return addresses, which follow it, the innermost first.
#[derive(Debug)]
#[repr(C)]
pub struct Trace {
    /// The header, of kind [`RAW`](kind::RAW).
    pub header: rt_gc::header::Header,
    /// How many addresses follow.
    pub count: usize,
}

/// The frame pointer of the function this is written in.
#[cfg(not(miri))]
#[inline]
fn frame_pointer() -> usize {
    let frame: usize;
    // SAFETY: copies a register.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        std::arch::asm!("mov {}, x29", out(reg) frame, options(nomem, nostack, preserves_flags));
    }
    // SAFETY: copies a register.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        std::arch::asm!("mov {}, rbp", out(reg) frame, options(nomem, nostack, preserves_flags));
    }
    frame
}

/// Miri has no frames to walk.
#[cfg(miri)]
fn frame_pointer() -> usize {
    0
}

/// The return addresses of the calls under way, up to `limit`. Without the bounds of the stack there are none.
fn return_addresses(limit: usize) -> Vec<usize> {
    let base = core_ctx::with(core_ctx::CoreContext::stack_base);
    let mut frame = frame_pointer();
    let mut addresses = Vec::new();
    // Both targets keep at the frame pointer that of the caller, and the return address in the next word. Each frame is
    // above the one it calls and under the base of the stack.
    while addresses.len() < limit && frame != 0 && frame.is_multiple_of(8) && frame + 16 <= base.addr() {
        // SAFETY: two words of the stack in use: from the frame of this function up to the base.
        let [caller, address] = unsafe { base.with_addr(frame).cast::<std::ffi::c_void>().cast::<[usize; 2]>().read() };
        addresses.push(address);
        if caller <= frame {
            break;
        }
        frame = caller;
    }
    addresses
}

/// The trace of the calls under way, or null when there is no frame or no memory: an error without its stack is better
/// than none.
pub(crate) fn capture() -> *mut u8 {
    let addresses = return_addresses(DEFAULT_LIMIT);
    if addresses.is_empty() {
        return std::ptr::null_mut();
    }
    let Ok(trace) = Heap::try_alloc(kind::RAW, size_of::<Trace>() + size_of_val(&*addresses)) else {
        return std::ptr::null_mut();
    };
    // SAFETY: a new object with room for the start and the addresses.
    unsafe {
        let start = trace.cast::<Trace>();
        (*start.as_ptr()).count = addresses.len();
        start.add(1).cast::<usize>().copy_from_nonoverlapping(NonNull::from(&*addresses).cast(), addresses.len());
    }
    trace.as_ptr()
}
