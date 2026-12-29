//! Rejected promises that nothing handles (005 FR-015). A promise may get its handler after it is rejected, in the same
//! task or in a microtask, so the core keeps those without one and looks at them when its microtasks are done.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::OnceLock;

use rt_gc::{Heap, RootHandle, Roots};

use crate::promise::{FLAG_HANDLED, Promise};
use crate::turns::Owner;

/// A rejection, whose error is alive while this is.
#[derive(Debug)]
pub struct Rejection {
    error: RootHandle,
    owner: Owner,
}

impl Rejection {
    /// Keeps `error`, a live error of the code of `owner`.
    pub(crate) fn new(error: NonNull<u8>, owner: Owner) -> Self {
        Self { error: Heap::root(error), owner }
    }

    /// The request whose code rejected the promise, or the core.
    #[must_use]
    pub fn owner(&self) -> Owner {
        self.owner
    }

    /// The stack of its error.
    #[must_use]
    pub fn text(&self) -> String {
        // SAFETY: the handle keeps the error alive.
        unsafe { crate::backtrace::stack(self.error.object()) }
    }
}

/// Takes a rejection that nothing handles.
type Report = fn(&Rejection);

static REPORT: OnceLock<Report> = OnceLock::new();

thread_local! {
    /// The promises of this core rejected without a handler since the last check, in the order of their rejections, with
    /// the owner of the code that rejected each one.
    static REJECTED: RefCell<Vec<(NonNull<u8>, Owner)>> = const { RefCell::new(Vec::new()) };
}

/// Sets what is done with each unhandled rejection, before the cores start: the runtime logs it and ends the request it
/// belongs to.
///
/// # Panics
///
/// When it is set already.
pub fn set_report(report: Report) {
    assert!(REPORT.set(report).is_ok(), "the report of rejections is set twice");
}

/// Keeps a promise that has just been rejected without a handler.
pub(crate) fn add(promise: NonNull<u8>) {
    REJECTED.with_borrow_mut(|rejected| rejected.push((promise, Owner::current())));
}

pub(crate) fn roots(roots: &mut Roots<'_>) {
    REJECTED.with_borrow(|rejected| {
        for (promise, _) in rejected {
            // SAFETY: a live promise when it was added, and kept alive since then.
            unsafe { roots.value(promise.as_ptr()) };
        }
    });
}

pub(crate) fn stop() {
    REJECTED.with_borrow_mut(Vec::clear);
}

/// Reports the promises rejected since the last check that still have no handler, once each, and gives how many there
/// were. [`microtasks::run`](crate::microtasks::run) calls it at its end; the end of an arena must come after it, since
/// a promise may be there.
pub fn check() -> usize {
    // The synchronous code of a parked turn has not ended, so it may still handle its own.
    let rejected: Vec<_> =
        REJECTED.with_borrow_mut(|rejected| rejected.extract_if(.., |(_, owner)| !owner.is_parked()).collect());
    let reasons: Vec<(NonNull<u8>, Owner)> = rejected
        .into_iter()
        .filter_map(|(promise, owner)| {
            // SAFETY: the list has kept the promise alive, and nothing has allocated since it was emptied.
            let promise = unsafe { promise.cast::<Promise>().as_ref() };
            let reason = NonNull::new(promise.reason).filter(|_| promise.flags & FLAG_HANDLED == 0)?;
            Some((reason, owner))
        })
        .collect();
    // A report may allocate, and so collect: the errors stay alive until every one is reported.
    let kept: Vec<Rejection> = reasons.into_iter().map(|(error, owner)| Rejection::new(error, owner)).collect();
    if let Some(report) = REPORT.get() {
        for rejection in &kept {
            report(rejection);
        }
    }
    kept.len()
}
