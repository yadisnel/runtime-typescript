//! The stack of an error: the return addresses of the calls that made it, found by walking the frame
//! pointers, with which every rt executable is built.

use std::cell::Cell;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};

use rt_gc::generations::write_barrier;
use rt_gc::object::kind;
use rt_gc::{Heap, core_ctx};

use crate::error::ErrorObject;
use crate::{promise, symbolize, turns};

/// The frames an error keeps while `Error.stackTraceLimit` is not set.
pub const DEFAULT_LIMIT: usize = 32;

/// The addresses kept over the limit, for the constructors of the error classes: an `AggregateError` has two.
pub const CONSTRUCTORS: usize = 2;

thread_local! {
    /// `Error.stackTraceLimit` of the core.
    static LIMIT: Cell<usize> = const { Cell::new(DEFAULT_LIMIT) };
}

/// Whether the stacks have every frame.
static FULL: AtomicBool = AtomicBool::new(false);

/// Makes the stacks have the frames of the runtime and of the standard library too (`RT_BACKTRACE=full`).
pub fn set_full(full: bool) {
    FULL.store(full, Ordering::Relaxed);
}

/// Whether [`set_full`] asked for every frame.
#[must_use]
pub fn is_full() -> bool {
    FULL.load(Ordering::Relaxed)
}

/// How many frames the errors made from now on in this core keep.
#[must_use]
pub fn limit() -> usize {
    LIMIT.get()
}

/// Sets [`limit`].
pub fn set_limit(limit: usize) {
    LIMIT.set(limit);
}

/// The start of the object with the return addresses, which follow it, the innermost first.
#[derive(Debug)]
#[repr(C)]
pub struct Trace {
    /// The header, of kind [`RAW`](kind::RAW).
    pub header: rt_gc::header::Header,
    /// How many addresses follow.
    pub count: usize,
    /// How many frames the stack may have: an address has several when the compiler inlined calls there.
    pub limit: usize,
}

/// The frame pointer of the function this is written in. Miri has no frames to walk.
macro_rules! frame_pointer {
    () => {{
        #[cfg(miri)]
        let frame = 0_usize;
        #[cfg(not(miri))]
        let frame: usize;
        // SAFETY: copies a register.
        #[cfg(all(not(miri), target_arch = "aarch64"))]
        unsafe {
            std::arch::asm!("mov {}, x29", out(reg) frame, options(nomem, nostack, preserves_flags));
        }
        // SAFETY: copies a register.
        #[cfg(all(not(miri), target_arch = "x86_64"))]
        unsafe {
            std::arch::asm!("mov {}, rbp", out(reg) frame, options(nomem, nostack, preserves_flags));
        }
        frame
    }};
}
pub(crate) use frame_pointer;

/// The bit of an address of a trace where an `async` function waits for the one before it. No address of code has it.
const WAITS: usize = 1 << (usize::BITS - 1);

/// The address of a trace, and whether an `async` function waits there.
pub(crate) const fn place(address: usize) -> (usize, bool) {
    (address & !WAITS, address & WAITS != 0)
}

/// Gives `visit` the return address of each call under way from the one with the frame at `frame` on, until it is false.
/// Without the bounds of the stack there are none. A signal handler may call it.
///
/// # Safety
///
/// `frame` is a frame pointer of this thread, or any address above the lowest one of its stack in use.
pub(crate) unsafe fn walk(mut frame: usize, mut visit: impl FnMut(usize) -> bool) {
    let base = core_ctx::with(core_ctx::CoreContext::stack_base);
    // Both targets keep at the frame pointer that of the caller, and the return address in the next word. Each frame is
    // above the one it calls and under the base of the stack.
    while frame != 0 && frame.is_multiple_of(8) && frame <= base.addr().saturating_sub(16) {
        // SAFETY: two words of the stack in use: from the frame of the caller's contract up to the base.
        let [caller, address] = unsafe { base.with_addr(frame).cast::<std::ffi::c_void>().cast::<[usize; 2]>().read() };
        if !visit(address) || caller <= frame {
            break;
        }
        frame = caller;
    }
}

/// The return address of the function that called the one with the frame at `frame`, or 0.
pub(crate) fn outer(frame: usize) -> usize {
    let (mut found, mut left) = (0, 2_u8);
    // SAFETY: the frame of a function that runs.
    unsafe {
        walk(frame, |address| {
            left -= 1;
            found = if left == 0 { address } else { 0 };
            left > 0
        });
    }
    found
}

/// The return addresses of the calls under way, up to `limit`: those of compiled code, or all of them in a full stack.
/// After them go the places where `async` functions wait for the code that runs, which [`place`] tells apart.
#[must_use]
pub fn calls(limit: usize) -> Vec<usize> {
    let full = is_full();
    let mut addresses = Vec::new();
    if limit == 0 {
        return addresses;
    }
    let frame = frame_pointer!();
    // SAFETY: the frame of this function, and the state of the running code.
    unsafe {
        walk(frame, |address| {
            if full || symbolize::is_compiled(address) {
                addresses.push(address);
            }
            addresses.len() < limit
        });
        if addresses.len() < limit {
            promise::callers(turns::running(), |address| {
                addresses.push(address | WAITS);
                addresses.len() < limit
            });
        }
    }
    addresses
}

/// The trace of the calls under way, or null when there is no frame or no memory: an error without its stack is better
/// than none.
fn capture() -> *mut u8 {
    let limit = limit();
    let addresses = calls(if limit == 0 { 0 } else { limit.saturating_add(CONSTRUCTORS) });
    if addresses.is_empty() {
        return std::ptr::null_mut();
    }
    let Some(trace) = Heap::try_alloc_spare(kind::RAW, size_of::<Trace>() + size_of_val(&*addresses)) else {
        return std::ptr::null_mut();
    };
    // SAFETY: a new object with room for the start and the addresses.
    unsafe {
        let start = trace.cast::<Trace>();
        (*start.as_ptr()).count = addresses.len();
        (*start.as_ptr()).limit = limit;
        start.add(1).cast::<usize>().copy_from_nonoverlapping(NonNull::from(&*addresses).cast(), addresses.len());
    }
    trace.as_ptr()
}

/// Gives a new error its trace.
///
/// # Safety
///
/// `error` is a live error of the heap that a handle or the stack keeps alive.
pub(crate) unsafe fn record(error: NonNull<u8>) {
    let trace = capture();
    let field = error.cast::<ErrorObject>().as_ptr();
    // SAFETY: the caller's contract; the trace is in the heap, so the barrier finds no arena pointer.
    unsafe {
        let _ = write_barrier(error, (&raw const (*field).trace).cast(), trace);
        (*field).trace = trace;
    }
}

/// The addresses of the trace of an error and how many frames they may give, or `None` when it has its text already or never had a trace.
///
/// # Safety
///
/// `trace` is the field of a live error.
pub(crate) unsafe fn addresses<'t>(trace: *mut u8) -> Option<(&'t [usize], usize)> {
    let trace = NonNull::new(trace)?;
    // SAFETY: the caller's contract; an object of kind `RAW` in that field is a trace, with its addresses after it.
    unsafe {
        if rt_gc::object::header(trace).type_id() != kind::RAW {
            return None;
        }
        let trace = trace.cast::<Trace>();
        let Trace { count, limit, .. } = *trace.as_ref();
        Some((std::slice::from_raw_parts(trace.add(1).cast().as_ptr(), count), limit))
    }
}
