//! The slow work of a core that runs elsewhere, as the key of a password (046 FR-004): the runtime gives it to its
//! blocking pool, and the core settles a promise when it ends.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::pin::Pin;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use rt_gc::Roots;

use crate::entry::object;
use crate::error::ErrorClass;
use crate::fail::{arena_store, error};
use crate::promise::{reject, resolve};

/// Work for another thread. It gives what the core does with the outcome.
pub type Work = Box<dyn FnOnce() -> Ending + Send>;

/// What the core does when the work has ended, with the object that keeps the outcome: it may leave an error for the
/// promise.
pub type Ending = Box<dyn FnOnce(NonNull<u8>) -> Result<(), NonNull<u8>> + Send>;

/// What the runtime does for the work.
#[derive(Clone, Copy)]
pub struct Host {
    /// Runs the work of the number it is given on another thread, and then calls [`end`] on this core with that number.
    pub start: fn(i64, Work),
}

impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host").finish_non_exhaustive()
    }
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Work that has not ended.
struct Waiting {
    promise: NonNull<u8>,
    /// Where the outcome goes.
    out: NonNull<u8>,
}

thread_local! {
    static WAITING: RefCell<BTreeMap<i64, Waiting>> = const { RefCell::new(BTreeMap::new()) };
    static LAST: Cell<i64> = const { Cell::new(0) };
    static IDLE: RefCell<Vec<Waker>> = const { RefCell::new(Vec::new()) };
}

/// Sets the host, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_host(host: Host) {
    assert!(HOST.set(host).is_ok(), "the host of the slow work is set twice");
}

pub(crate) fn roots(roots: &mut Roots<'_>) {
    WAITING.with_borrow(|waiting| {
        for job in waiting.values() {
            // SAFETY: live objects when the work started, and kept alive since then.
            unsafe {
                roots.value(job.promise.as_ptr());
                roots.value(job.out.as_ptr());
            }
        }
    });
}

pub(crate) fn stop() {
    WAITING.with_borrow_mut(BTreeMap::clear);
    wake_idle();
}

fn wake_idle() {
    IDLE.with_borrow_mut(std::mem::take).into_iter().for_each(Waker::wake);
}

/// Runs `work` on another thread. Its ending gets `out`, and then `promise` is settled.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value, and `out` an object of the heap.
///
/// # Panics
///
/// Without a host.
pub(crate) unsafe fn start(promise: *mut u8, out: *mut u8, work: Work) {
    let host = HOST.get().expect("a host for the slow work");
    let id = LAST.get() + 1;
    LAST.set(id);
    WAITING.with_borrow_mut(|waiting| waiting.insert(id, Waiting { promise: object(promise), out: object(out) }));
    (host.start)(id, work);
}

/// Settles the promise of the work `id`, with what it left or with the text of why it did not run, and then calls
/// `run_microtasks`. Nothing after the core stopped.
pub fn end(id: i64, outcome: Result<Ending, String>, run_microtasks: impl FnOnce()) {
    let Some((promise, out)) = WAITING.with_borrow(|all| all.get(&id).map(|job| (job.promise, job.out))) else {
        return;
    };
    // The table keeps both alive while the ending allocates.
    let ended = match outcome {
        Ok(ending) => ending(out),
        Err(why) => Err(error(ErrorClass::Error, "ERR_BLOCKING", &why)),
    };
    // SAFETY: a pending promise of the heap without a value, and an error of the heap.
    let settled = unsafe {
        match ended {
            Ok(()) => resolve(promise, promise.as_ptr()),
            Err(failure) => reject(promise, failure.as_ptr()),
        }
    };
    if let Err(store) = settled {
        arena_store(store);
    }
    WAITING.with_borrow_mut(|waiting| waiting.remove(&id));
    run_microtasks();
    if is_idle() {
        wake_idle();
    }
}

/// Whether the core waits for no work.
#[must_use]
pub fn is_idle() -> bool {
    WAITING.with_borrow(BTreeMap::is_empty)
}

/// Ready when the core waits for no work.
#[derive(Clone, Copy, Debug, Default)]
pub struct Idle;

impl Future for Idle {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if is_idle() {
            return Poll::Ready(());
        }
        IDLE.with_borrow_mut(|idle| idle.push(context.waker().clone()));
        Poll::Pending
    }
}
