//! The microtasks of a core (009 FR-005): functions with their environment, run in the order they were queued. The
//! runtime runs them after each task, before the next one.

use std::cell::RefCell;
use std::collections::VecDeque;

use rt_gc::core_ctx;
use rt_gc::{Heap, Roots};

/// A function of compiled code and the object it takes.
type Microtask = (extern "C-unwind" fn(*mut u8), *mut u8);

/// What `RT_CORE` points to.
type Queue = RefCell<VecDeque<Microtask>>;

/// Makes the queue of the current core; its environments are roots of the heap.
pub(crate) fn start() {
    let queue = Box::into_raw(Box::new(Queue::default()));
    core_ctx::with(|core| core.set_microtasks(queue.cast()));
    Heap::add_root_source(roots);
}

/// Frees the queue of the current core.
pub(crate) fn stop() {
    let queue = core_ctx::with(|core| {
        let queue = core.microtasks().cast::<Queue>();
        core.set_microtasks(std::ptr::null_mut());
        queue
    });
    // SAFETY: the box of `start`; the context does not have it any more.
    drop(unsafe { Box::from_raw(queue) });
}

fn with_queue<R>(f: impl FnOnce(&mut VecDeque<Microtask>) -> R) -> R {
    let queue = core_ctx::with(|core| core.microtasks().cast_const().cast::<Queue>());
    // SAFETY: null or the box of `start`, which lives until `stop`.
    let queue = unsafe { queue.as_ref() }.expect("the core has no microtask queue: rt_abi::start_core was not called");
    f(&mut queue.borrow_mut())
}

fn roots(roots: &mut Roots<'_>) {
    with_queue(|queue| {
        for (_, env) in queue {
            // SAFETY: `enqueue` took null or a live object, and the queue has kept it alive.
            unsafe { roots.value(*env) };
        }
    });
}

/// Queues `f` with `env`.
///
/// # Safety
///
/// `env` is null or a live object, and `f` takes it.
///
/// # Panics
///
/// When the core has no queue.
pub unsafe fn enqueue(f: extern "C-unwind" fn(*mut u8), env: *mut u8) {
    with_queue(|queue| queue.push_back((f, env)));
}

/// Runs the queued microtasks and those they queue, until there are none, and then reports the rejections that nothing
/// handles. Gives how many microtasks there were.
///
/// # Panics
///
/// When the core has no queue.
pub fn run() -> usize {
    let mut count = 0;
    while let Some((f, env)) = with_queue(VecDeque::pop_front) {
        f(env);
        count += 1;
    }
    crate::rejection::check();
    count
}
