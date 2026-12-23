//! The stacks that wait (FR-004). The code of a core runs on several stacks by turns. The collector reads the one in use
//! from its stack pointer; those that wait are in a list of the heap from the moment their code leaves them.

use crate::arena::{Arena, ArenaPins};
use crate::conservative::{Registers, save_registers};
use crate::core_ctx;
use crate::heap::with_cell;

/// The part in use of a stack that waits: from the stack pointer of its code to its highest address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParkedStack {
    here: usize,
    base: *const u8,
}

impl ParkedStack {
    /// The start and the end of its words.
    pub(crate) fn words(self) -> (*const u8, *const u8) {
        (self.base.with_addr(self.here.min(self.base.addr())), self.base)
    }
}

/// What the code of a task has in the context of the core: its stack, its arena, whether it serves a request and its
/// trace.
#[derive(Debug, Clone, Copy)]
pub struct TaskContext {
    stack: *const u8,
    arena: *const (),
    request: u32,
    trace: [u64; 4],
}

impl TaskContext {
    /// That of the running code.
    #[must_use]
    pub fn current() -> Self {
        core_ctx::with(|core| Self {
            stack: core.stack_base(),
            arena: core.arena(),
            request: core.request.get(),
            trace: core.trace(),
        })
    }

    /// Makes it that of the running code.
    ///
    /// # Safety
    ///
    /// The running code is on its stack, and its arena is in use.
    pub unsafe fn make_current(self) {
        core_ctx::with(|core| {
            core.stack_base.set(self.stack);
            core.arena.set(self.arena);
            core.request.set(self.request);
            core.set_trace(self.trace);
        });
    }
}

/// Runs `leave`, which goes to another stack and comes back. In the meantime the collector reads this one too.
#[inline(never)]
pub fn while_parked(leave: impl FnOnce()) {
    let mut registers = Registers::default();
    let here = save_registers!(registers);
    let stack = ParkedStack { here, base: core_ctx::with(core_ctx::CoreContext::stack_base) };
    with_cell(|cell| cell.stacks.borrow_mut().push(stack));
    leave();
    with_cell(|cell| cell.stacks.borrow_mut().retain(|other| *other != stack));
    std::hint::black_box(&registers);
}

/// Parks the running code: runs `leave`, which goes to the code of `outside` and comes back when this one has another
/// turn. Gives the context of the code that comes back here, and what keeps the arenas of this one until it drops, also
/// when their tasks end.
///
/// # Safety
///
/// `leave` goes to the stack of `outside`, whose arena is in use, and comes back in this thread.
pub unsafe fn park(outside: TaskContext, leave: impl FnOnce()) -> (TaskContext, ArenaPins) {
    let own = TaskContext::current();
    let pins = Arena::pin_current();
    let mut back = outside;
    while_parked(|| {
        // SAFETY: the caller's contract.
        unsafe { outside.make_current() };
        leave();
        back = TaskContext::current();
    });
    // SAFETY: the code is on its stack again, and `pins` has kept its arena.
    unsafe { own.make_current() };
    (back, pins)
}
