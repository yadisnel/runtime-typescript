//! Per-core hooks, which the collector uses. `on_core_start` runs on each
//! core before `main`, `on_core_stop` after `main` returns, `on_task_end` when a task started with [`spawn`] ends (by
//! returning or by being dropped unfinished), and `on_idle` while the core has no ready task: as long as one idle hook
//! returns `true` the core does not sleep and calls them again. The cores read the hooks when they start, so they are
//! registered before [`Runtime::run`](crate::Runtime::run); registering one while the runtime runs panics.

use std::cell::RefCell;
use std::future::Future as StdFuture;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use rt_engine::engine::core::coroutine::make_coroutine;
use rt_engine::engine::core::idle_cpu_handler::{IdleCpuHandler, IdleCpuHandlerResult};
use rt_engine::engine::core::reactor::set_idle_cpu_handler;

use crate::CoreId;

/// The registered hooks of each kind.
struct Hooks {
    start: Vec<fn(CoreId)>,
    stop: Vec<fn(CoreId)>,
    task_end: Vec<fn()>,
    idle: Vec<fn() -> bool>,
}

static HOOKS: Mutex<Hooks> =
    Mutex::new(Hooks { start: Vec::new(), stop: Vec::new(), task_end: Vec::new(), idle: Vec::new() });
/// Set when the runtime starts its cores; registering is refused from then on.
static FROZEN: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// This core's `on_task_end` hooks, copied when the core starts.
    static TASK_END: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) };
}

fn register(add: impl FnOnce(&mut Hooks)) {
    assert!(!FROZEN.load(Ordering::SeqCst), "a core hook is registered after Runtime::run started the cores");
    add(&mut HOOKS.lock().unwrap_or_else(PoisonError::into_inner));
}

/// Registers `hook`, run on each core before `main`.
///
/// # Panics
///
/// When the runtime already runs.
pub fn on_core_start(hook: fn(CoreId)) {
    register(|hooks| hooks.start.push(hook));
}

/// Registers `hook`, run on each core after `main` returns.
///
/// # Panics
///
/// When the runtime already runs.
pub fn on_core_stop(hook: fn(CoreId)) {
    register(|hooks| hooks.stop.push(hook));
}

/// Registers `hook`, run on the task's core after each task started with [`spawn`] ends.
///
/// # Panics
///
/// When the runtime already runs.
pub fn on_task_end(hook: fn()) {
    register(|hooks| hooks.task_end.push(hook));
}

/// Registers `hook`, run while the core has no ready task; returning `true` means more idle work remains.
///
/// # Panics
///
/// When the runtime already runs.
pub fn on_idle(hook: fn() -> bool) {
    register(|hooks| hooks.idle.push(hook));
}

/// Refuses further registrations; called once before the cores start.
pub(crate) fn freeze() {
    FROZEN.store(true, Ordering::SeqCst);
}

/// Runs the start hooks of `core` and installs its task-end and idle hooks; called on the core before `main`.
pub(crate) fn core_started(core: CoreId) {
    let (start, task_end, idle) = {
        let hooks = HOOKS.lock().unwrap_or_else(PoisonError::into_inner);
        (hooks.start.clone(), hooks.task_end.clone(), hooks.idle.clone())
    };
    TASK_END.with(|hooks| *hooks.borrow_mut() = task_end);
    if !idle.is_empty() {
        set_idle_cpu_handler(IdleCpuHandler::new(move |_| {
            // Every hook runs, so that each one gets its turn even when an earlier one has more work.
            let more = idle.iter().fold(false, |more, hook| hook() | more);
            if more { IdleCpuHandlerResult::InterruptedByHigherPriorityTask } else { IdleCpuHandlerResult::NoMoreWork }
        }));
    }
    for hook in start {
        hook(core);
    }
}

/// Runs the stop hooks of `core`; called on the core after `main` returned. A task that ends from then on runs no
/// `on_task_end` hook: the program is over, and the thread of the core drops what it kept, in no order that a hook knows.
pub(crate) fn core_stopped(core: CoreId) {
    TASK_END.take();
    let stop = HOOKS.lock().unwrap_or_else(PoisonError::into_inner).stop.clone();
    for hook in stop {
        hook(core);
    }
}

/// Runs this core's task-end hooks when dropped: at the end of a task, also one dropped unfinished.
struct TaskEnd;

impl Drop for TaskEnd {
    fn drop(&mut self) {
        // A thread that ends drops its own values, and some of them start tasks that say goodbye.
        let hooks = TASK_END.try_with(|hooks| hooks.borrow().clone());
        for hook in hooks.unwrap_or_default() {
            hook();
        }
    }
}

/// Starts `task` as a task of the current core, without waiting for it; the `on_task_end` hooks run when it ends.
///
/// # Panics
///
/// Outside a core thread of a running runtime.
pub fn spawn(task: impl StdFuture<Output = ()> + 'static) {
    assert!(rt_engine::engine::core::reactor::engine_is_ready(), "spawn() is called outside a core thread");
    let end = TaskEnd;
    // The coroutine keeps itself until it completes; its future is not needed.
    let _ = make_coroutine(async move {
        let _end = end;
        task.await;
        Ok(())
    });
}
