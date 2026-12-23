//! The stacks of compiled code (009 FR-012, D-080): every turn runs on a thread of the engine, which leaves its core and
//! comes back with its stack.

use std::cell::Cell;
use std::rc::Rc;

pub use rt_abi::turns::Owner;
use rt_abi::{microtasks, turns};
use rt_engine::engine::core::reactor::yield_;
use rt_engine::engine::core::thread::{Thread, ThreadAttributes, async_with_attributes};
use rt_engine::engine::coroutine::as_future::as_future;
use rt_gc::OutOfMemory;

/// The stack of a turn.
const STACK: usize = 1 << 20;
/// What the thread of the engine has on the stack before the turn starts.
const START: usize = 4 << 10;

/// Gives the core to the reactor; returns when the thread has it again.
pub(crate) fn leave() {
    Thread::yield_();
}

fn attributes() -> ThreadAttributes {
    ThreadAttributes { stack_size: STACK, ..ThreadAttributes::default() }
}

/// Runs `f`, compiled code of `owner`, and then its microtasks, in a turn that yields when it uses up its quota. It
/// starts when no other turn of `owner` is parked.
///
/// # Errors
///
/// [`OutOfMemory`] when there is no memory for its stack; then `f` has not run.
///
/// # Panics
///
/// When `f` panics.
pub async fn turn<R: 'static>(owner: Owner, f: impl FnOnce() -> R + 'static) -> Result<R, OutOfMemory> {
    loop {
        if turns::is_running() {
            // Compiled code started this task: it goes on first.
            let _ = yield_().await;
        } else if owner.is_parked() {
            owner.free().await;
        } else {
            break;
        }
    }
    let result = Rc::new(Cell::new(None));
    let has_started = Rc::new(Cell::new(false));
    let (to, started) = (Rc::clone(&result), Rc::clone(&has_started));
    let thread = async_with_attributes(attributes(), move || {
        started.set(true);
        to.set(Some(turns::run(owner, STACK - START, f)));
    });
    let _ = as_future(thread).await;
    if !has_started.get() {
        return Err(OutOfMemory { size: STACK });
    }
    Ok(result.take().expect("the code of a turn panicked"))
}

/// Runs the microtasks that can run, and reports the rejections that nothing handles. Inside a turn it leaves them for
/// the end of that turn.
pub(crate) fn run_microtasks() {
    if turns::is_running() {
        return;
    }
    // Each round ends without microtasks or parks a turn, and a core parks so many: above that no turn yields.
    while microtasks::is_pending() {
        let mut thread = async_with_attributes(attributes(), || turns::run_microtasks(STACK - START));
        if thread.failed() {
            // Without memory for a stack, they run on this one and do not yield.
            thread.ignore_ready_future();
            break;
        }
    }
    microtasks::run();
}
