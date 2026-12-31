//! The microtasks of a core: functions with their environment, run in the order they were queued. The
//! runtime runs them after each task, before the next one. Each one runs in the arena of its environment, without one
//! when the environment is in the heap, and not at all when that arena has ended.

use std::cell::RefCell;
use std::collections::VecDeque;

use rt_gc::core_ctx;
use rt_gc::{Arena, ArenaId, Heap, Roots};

use crate::turns::{self, Owner};

/// A function of compiled code to run.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Microtask {
    pub f: extern "C-unwind" fn(*mut u8),
    /// The object it takes, or null.
    pub env: *mut u8,
    /// The arena of the object, where the function runs.
    pub arena: ArenaId,
    /// Whether the object is the state struct of an `async` function.
    pub is_state: bool,
    /// The request whose code asked for it. While a turn of it is parked, the function waits.
    pub owner: Owner,
    /// The number that the program gave that code.
    pub context: i64,
}

/// Microtasks in the order they run.
pub(crate) type Queue = VecDeque<Microtask>;

/// What `RT_CORE` points to.
type SharedQueue = RefCell<Queue>;

/// Makes the queue of the current core; its environments are roots of the heap.
pub(crate) fn start() {
    let queue = Box::into_raw(Box::new(SharedQueue::default()));
    core_ctx::with(|core| core.set_microtasks(queue.cast()));
    Heap::add_root_source(roots);
}

/// Frees the queue of the current core.
pub(crate) fn stop() {
    let queue = core_ctx::with(|core| {
        let queue = core.microtasks().cast::<SharedQueue>();
        core.set_microtasks(std::ptr::null_mut());
        queue
    });
    // SAFETY: the box of `start`; the context does not have it any more.
    drop(unsafe { Box::from_raw(queue) });
}

fn with_queue<R>(f: impl FnOnce(&mut Queue) -> R) -> R {
    let queue = core_ctx::with(|core| core.microtasks().cast_const().cast::<SharedQueue>());
    // SAFETY: null or the box of `start`, which lives until `stop`.
    let queue = unsafe { queue.as_ref() }.expect("the core has no microtask queue: rt_abi::start_core was not called");
    f(&mut queue.borrow_mut())
}

fn roots(roots: &mut Roots<'_>) {
    let mut of_queue = |queue: &Queue| {
        for task in queue.iter().filter(|task| task.arena == ArenaId::default()) {
            // SAFETY: `add` took null or a live object, and the queue has kept it alive.
            unsafe { roots.value(task.env) };
        }
    };
    with_queue(|queue| of_queue(queue));
    turns::each_parked_queue(of_queue);
    // SAFETY: null, or the state of the running function, which this keeps alive; one of an arena is alive with it.
    unsafe { roots.value(turns::running()) };
}

/// Queues a microtask: after the parked turn of its owner, when there is one.
pub(crate) fn add(task: Microtask) {
    if turns::with_parked_queue(task.owner, |queue| queue.push_back(task)).is_none() {
        with_queue(|queue| queue.push_back(task));
    }
}

/// Takes out the microtasks of `owner`, whose turn is about to be parked.
pub(crate) fn take_of(owner: Owner) -> Queue {
    with_queue(|queue| {
        let (own, others) = queue.drain(..).partition(|task| task.owner == owner);
        *queue = others;
        own
    })
}

/// Queues again the microtasks of a turn that goes on.
pub(crate) fn put_back(mut tasks: Queue) {
    with_queue(|queue| queue.append(&mut tasks));
}

/// Whether there are microtasks that can run now.
///
/// # Panics
///
/// When the core has no queue.
#[must_use]
pub fn is_pending() -> bool {
    with_queue(|queue| !queue.is_empty())
}

/// Whether code of `owner` waits to run: a microtask, or a turn that is parked.
pub(crate) fn has_code_of(owner: Owner) -> bool {
    owner.is_parked() || with_queue(|queue| queue.iter().any(|task| task.owner == owner))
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
    // SAFETY: the caller's contract.
    unsafe { go_on(f, env, false) };
}

/// Queues a microtask as [`enqueue`] does; `is_state` says that `env` is the state struct of an `async` function.
///
/// # Safety
///
/// As in [`enqueue`], and `env` is what `is_state` says.
pub(crate) unsafe fn go_on(f: extern "C-unwind" fn(*mut u8), env: *mut u8, is_state: bool) {
    add(Microtask { f, env, arena: Arena::id_of(env), is_state, owner: Owner::current(), context: turns::context() });
}

/// Queues a function without state, which gets null, for the code of the runtime.
///
/// # Panics
///
/// When the core has no queue.
pub fn enqueue_function(f: extern "C-unwind" fn(*mut u8)) {
    add(Microtask {
        f,
        env: std::ptr::null_mut(),
        arena: ArenaId::default(),
        is_state: false,
        owner: Owner::current(),
        context: turns::context(),
    });
}

/// Runs the queued microtasks and those they queue, until there are none, and then reports the rejections that nothing
/// handles. Gives how many microtasks ran.
///
/// # Panics
///
/// When the core has no queue.
pub fn run() -> usize {
    let mut count = 0;
    loop {
        while let Some(Microtask { f, env, arena, is_state, owner, context }) = with_queue(VecDeque::pop_front) {
            let state = if is_state { env } else { std::ptr::null_mut() };
            count += usize::from(turns::owned(owner, context, state, || Arena::resume(arena, || f(env))).is_some());
        }
        // A program may be told of a rejection, and then its code goes on.
        crate::rejection::check();
        if !is_pending() {
            crate::calls::code_ran();
            return count;
        }
    }
}
