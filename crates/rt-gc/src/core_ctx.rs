//! `RT_CORE`, the context of the current core (010 FR-010): one thread-local value that generated code reads at fixed
//! offsets. On Linux it is an ELF thread-local of the initial-exec model, the technique of the engine
//! (`util/initial_exec_tls.rs`): its address is the thread pointer plus a constant the linker writes. Elsewhere, and
//! under Miri, which runs no assembly, it is a `thread_local!` with the same fields.

use std::cell::Cell;

/// The offsets of the fields of [`CoreContext`], for generated code.
pub mod offset {
    use super::CoreContext;
    use std::mem::offset_of;

    /// The core's number, 32 bits.
    pub const CORE_ID: usize = offset_of!(CoreContext, core_id);
    /// Whether the current task serves a request, 32 bits.
    pub const REQUEST: usize = offset_of!(CoreContext, request);
    /// The core's heap.
    pub const HEAP: usize = offset_of!(CoreContext, heap);
    /// The current arena, or null.
    pub const ARENA: usize = offset_of!(CoreContext, arena);
    /// The lowest address of the core's arenas.
    pub const ARENA_LO: usize = offset_of!(CoreContext, arena_lo);
    /// The bytes from [`ARENA_LO`] to the end of the core's highest arena block.
    pub const ARENA_SPAN: usize = offset_of!(CoreContext, arena_span);
    /// Not 0 while an incremental mark is under way.
    pub const MARKING: usize = offset_of!(CoreContext, marking);
    /// The highest address of the stack in use.
    pub const STACK_BASE: usize = offset_of!(CoreContext, stack_base);
    /// The microtask queue.
    pub const MICROTASKS: usize = offset_of!(CoreContext, microtasks);
    /// The engine's preemption monitor.
    pub const PREEMPTION: usize = offset_of!(CoreContext, preemption);
    /// The list of unhandled rejections.
    pub const REJECTIONS: usize = offset_of!(CoreContext, rejections);
    /// The state of `Math.random`, 16 bytes.
    pub const RANDOM: usize = offset_of!(CoreContext, random);
    /// The trace context of the current request, 32 bytes.
    pub const TRACE: usize = offset_of!(CoreContext, trace);
}

/// The state of one core that generated code and the runtime reach without a parameter. All zero bits are its initial
/// value.
#[derive(Debug)]
#[repr(C)]
pub struct CoreContext {
    core_id: Cell<u32>,
    pub(crate) request: Cell<u32>,
    pub(crate) heap: Cell<*const ()>,
    pub(crate) arena: Cell<*const ()>,
    pub(crate) arena_lo: Cell<usize>,
    pub(crate) arena_span: Cell<usize>,
    pub(crate) marking: Cell<usize>,
    pub(crate) stack_base: Cell<*const u8>,
    microtasks: Cell<*mut ()>,
    preemption: Cell<*const ()>,
    rejections: Cell<*mut ()>,
    random: Cell<[u64; 2]>,
    trace: Cell<[u64; 4]>,
}

impl CoreContext {
    /// The value of a thread that has not started a core.
    #[cfg(any(not(target_os = "linux"), miri))]
    const fn empty() -> Self {
        Self {
            core_id: Cell::new(0),
            request: Cell::new(0),
            heap: Cell::new(std::ptr::null()),
            arena: Cell::new(std::ptr::null()),
            arena_lo: Cell::new(0),
            arena_span: Cell::new(0),
            marking: Cell::new(0),
            stack_base: Cell::new(std::ptr::null()),
            microtasks: Cell::new(std::ptr::null_mut()),
            preemption: Cell::new(std::ptr::null()),
            rejections: Cell::new(std::ptr::null_mut()),
            random: Cell::new([0; 2]),
            trace: Cell::new([0; 4]),
        }
    }

    /// The core's number.
    pub fn core_id(&self) -> u32 {
        self.core_id.get()
    }

    /// Sets the core's number, when it starts.
    pub fn set_core_id(&self, id: u32) {
        self.core_id.set(id);
    }

    /// Whether the core's heap is made.
    pub fn has_heap(&self) -> bool {
        !self.heap.get().is_null()
    }

    /// The current arena, or null.
    pub fn arena(&self) -> *const () {
        self.arena.get()
    }

    /// The highest address of the stack in use, or null when nobody said it.
    pub fn stack_base(&self) -> *const u8 {
        self.stack_base.get()
    }

    /// Whether an incremental mark is under way.
    pub fn is_marking(&self) -> bool {
        self.marking.get() != 0
    }

    /// Whether the current task serves a request.
    pub fn in_request(&self) -> bool {
        self.request.get() != 0
    }

    /// The microtask queue, or null before it is made.
    pub fn microtasks(&self) -> *mut () {
        self.microtasks.get()
    }

    /// Sets the microtask queue.
    pub fn set_microtasks(&self, queue: *mut ()) {
        self.microtasks.set(queue);
    }

    /// The engine's preemption monitor, or null outside the engine.
    pub fn preemption(&self) -> *const () {
        self.preemption.get()
    }

    /// Sets the preemption monitor.
    pub fn set_preemption(&self, monitor: *const ()) {
        self.preemption.set(monitor);
    }

    /// The list of unhandled rejections, or null before it is made.
    pub fn rejections(&self) -> *mut () {
        self.rejections.get()
    }

    /// Sets the list of unhandled rejections.
    pub fn set_rejections(&self, list: *mut ()) {
        self.rejections.set(list);
    }

    /// The state of `Math.random`; all zeros until it is seeded.
    pub fn random(&self) -> [u64; 2] {
        self.random.get()
    }

    /// Sets the state of `Math.random`.
    pub fn set_random(&self, state: [u64; 2]) {
        self.random.set(state);
    }

    /// The trace context of the current request: the trace id in two words, the span id and the flags.
    pub fn trace(&self) -> [u64; 4] {
        self.trace.get()
    }

    /// Sets the trace context.
    pub fn set_trace(&self, trace: [u64; 4]) {
        self.trace.set(trace);
    }
}

/// Runs `f` on the context of the calling thread.
#[inline]
pub fn with<R>(f: impl FnOnce(&CoreContext) -> R) -> R {
    // SAFETY: `address` is the calling thread's copy: aligned, initialized to a valid value, alive while the thread
    // runs, and changed only through the `Cell`s of its fields.
    f(unsafe { &*address() })
}

/// The address of the calling thread's context; valid while the thread runs.
#[cfg(any(not(target_os = "linux"), miri))]
#[inline]
pub fn address() -> *const CoreContext {
    thread_local! {
        static RT_CORE: CoreContext = const { CoreContext::empty() };
    }
    RT_CORE.with(std::ptr::from_ref)
}

#[cfg(all(target_os = "linux", not(miri)))]
pub use crate::core_tls::address;
