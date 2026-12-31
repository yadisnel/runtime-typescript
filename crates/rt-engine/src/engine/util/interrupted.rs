//! The code that a signal interrupted, for the backtraces that its handler takes.
//!
//! The unwinder reads the tables of each function. The code that the kernel maps in every process (the vDSO, where
//! reading the clock runs) has none on arm64, so the walk of a handler that interrupts it ends there, before any call of
//! the program. The registers that the kernel keeps for the handler say where to go on: the return address and the frame
//! pointer. On x86-64 the vDSO has its tables, and the walk does not end in it.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;

/// The registers of a thread where a signal interrupted it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interrupted {
    /// The address of the instruction.
    pub ip: usize,
    /// The stack pointer.
    pub stack: usize,
    /// The register with the return address of the last call (x30); 0 on x86-64, which has none.
    pub link: usize,
    /// The frame pointer.
    pub frame: usize,
}

/// The bytes of `ucontext_t` before the registers, and the place of each one among them.
#[cfg(target_arch = "x86_64")]
mod place {
    pub(super) const REGISTERS: usize = 40;
    pub(super) const FRAME: usize = 10;
    pub(super) const STACK: usize = 15;
    pub(super) const IP: usize = 16;
    pub(super) const LINK: Option<usize> = None;
}
#[cfg(target_arch = "aarch64")]
mod place {
    pub(super) const REGISTERS: usize = 184;
    pub(super) const FRAME: usize = 29;
    pub(super) const STACK: usize = 31;
    pub(super) const IP: usize = 32;
    pub(super) const LINK: Option<usize> = Some(30);
}

impl Interrupted {
    /// The registers in the context that the kernel gives to a handler, or nothing without one.
    ///
    /// # Safety
    ///
    /// `context` is null or the third argument of a handler with `SA_SIGINFO` that has not returned.
    pub unsafe fn read(context: *const c_void) -> Option<Self> {
        if context.is_null() {
            return None;
        }
        // SAFETY: the caller's contract: a whole `ucontext_t`, whose registers are words from that place on.
        let register = |at: usize| unsafe {
            context.byte_add(place::REGISTERS).cast::<usize>().add(at).read()
        };
        Some(Self {
            ip: register(place::IP),
            stack: register(place::STACK),
            link: place::LINK.map_or(0, register),
            frame: register(place::FRAME),
        })
    }
}

thread_local! {
    /// What the handler that runs in this thread interrupted.
    static CURRENT: Cell<Option<Interrupted>> = const { Cell::new(None) };
}

/// Runs the work of a signal handler that interrupted `at`, so that its backtraces go on through it.
pub fn in_handler<R>(at: Option<Interrupted>, run: impl FnOnce() -> R) -> R {
    let before = CURRENT.replace(at);
    let result = run();
    CURRENT.set(before);
    result
}

/// What the running handler interrupted.
pub(crate) fn current() -> Option<Interrupted> {
    CURRENT.get()
}

/// Gives the return address of each call that some interrupted code was in, the innermost first, until the function that
/// it gets is false. The arguments before it are the stack pointer, the link register and the frame pointer. It runs in
/// signal handlers, so it neither allocates nor waits for a lock, and it reads nothing outside the stack in use.
pub type CallerWalk = fn(usize, usize, usize, &mut dyn FnMut(usize) -> bool);

static CALLER_WALK: OnceLock<CallerWalk> = OnceLock::new();

/// Sets how the backtraces go on when the unwinder stops at interrupted code. Whoever knows the bounds of the stacks
/// sets it; without it they end there. Only the first call counts.
pub fn set_caller_walk(walk: CallerWalk) {
    let _ = CALLER_WALK.set(walk);
}

/// Gives `visit` the calls that the code at `at` was in.
pub(crate) fn callers(at: Interrupted, visit: &mut dyn FnMut(usize) -> bool) {
    if let Some(walk) = CALLER_WALK.get() {
        walk(at.stack, at.link, at.frame, visit);
    }
}
