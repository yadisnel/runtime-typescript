//! A promise as a future of Rust: the runtime waits this way for the promise that the initialization of the modules gives
//! (009 FR-015).

use std::cell::RefCell;
use std::pin::Pin;
use std::ptr::NonNull;
use std::task::{Context, Poll, Waker};

use rt_gc::{Heap, OutOfMemory, RootHandle};

use crate::promise::{Promise, PromiseState, wait};
use crate::rejection::Rejection;
use crate::turns::Owner;

thread_local! {
    /// What waits on this core: the promise and who polls it.
    static WAITING: RefCell<Vec<(NonNull<u8>, Waker)>> = const { RefCell::new(Vec::new()) };
}

/// Ready when a promise is settled, with its error if it is rejected.
#[derive(Debug)]
pub struct Settled(RootHandle);

impl Settled {
    /// Waits for `promise`, which is handled from now on.
    ///
    /// # Errors
    ///
    /// [`OutOfMemory`] when there is no room for the continuation.
    ///
    /// # Safety
    ///
    /// `promise` is a live promise of the heap.
    pub unsafe fn new(promise: NonNull<u8>) -> Result<Self, OutOfMemory> {
        // SAFETY: the caller's contract, and `wake` takes the promise.
        unsafe { wait(promise.as_ptr(), promise, wake, 0)? };
        Ok(Self(Heap::root(promise)))
    }
}

impl Future for Settled {
    type Output = Result<(), Rejection>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let object = self.0.object();
        // SAFETY: the handle keeps the promise alive.
        let promise = unsafe { object.cast::<Promise>().as_ref() };
        match promise.state {
            PromiseState::Pending => {
                WAITING.with_borrow_mut(|waiting| {
                    waiting.retain(|(promise, _)| *promise != object);
                    waiting.push((object, context.waker().clone()));
                });
                Poll::Pending
            }
            PromiseState::Fulfilled => Poll::Ready(Ok(())),
            PromiseState::Rejected => {
                let reason = NonNull::new(promise.reason).expect("a rejection has an error");
                Poll::Ready(Err(Rejection::new(reason, Owner::current())))
            }
        }
    }
}

impl Drop for Settled {
    fn drop(&mut self) {
        let object = self.0.object();
        WAITING.with_borrow_mut(|waiting| waiting.retain(|(promise, _)| *promise != object));
    }
}

/// The microtask of a promise that is settled.
extern "C-unwind" fn wake(promise: *mut u8) {
    let ready: Vec<Waker> = WAITING.with_borrow_mut(|waiting| {
        waiting.extract_if(.., |(waits, _)| waits.as_ptr() == promise).map(|(_, waker)| waker).collect()
    });
    ready.into_iter().for_each(Waker::wake);
}
