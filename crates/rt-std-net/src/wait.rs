//! What the tasks of a core wait for: something that one of them has or gives, or that all look at.

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::task::{Poll, Waker};

/// Tasks that wait for a change.
#[derive(Debug, Default)]
pub struct Waiters(RefCell<Vec<Waker>>);

impl Waiters {
    /// Waits until `look` gives something. It looks again after each [`Waiters::wake`].
    pub async fn until<T>(&self, mut look: impl FnMut() -> Option<T>) -> T {
        poll_fn(|context| {
            if let Some(found) = look() {
                return Poll::Ready(found);
            }
            self.0.borrow_mut().push(context.waker().clone());
            Poll::Pending
        })
        .await
    }

    /// Makes every task look again.
    pub fn wake(&self) {
        self.0.take().into_iter().for_each(Waker::wake);
    }
}

/// A value that a task waits for and another one gives.
#[derive(Debug)]
pub struct Slot<T> {
    value: RefCell<Option<T>>,
    waker: RefCell<Option<Waker>>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self { value: RefCell::new(None), waker: RefCell::new(None) }
    }
}

impl<T> Slot<T> {
    /// Gives the value.
    pub fn settle(&self, value: T) {
        self.value.replace(Some(value));
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }

    /// Whether there is a value that nobody took.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.value.borrow().is_some()
    }

    /// Waits for the value and takes it.
    pub async fn wait(&self) -> T {
        poll_fn(|context| {
            if let Some(value) = self.value.take() {
                return Poll::Ready(value);
            }
            self.waker.replace(Some(context.waker().clone()));
            Poll::Pending
        })
        .await
    }
}

/// Something that one task has at a time. A task that goes away while it waits leaves no trace.
#[derive(Debug, Default)]
pub struct Gate {
    is_taken: Cell<bool>,
    waiters: Waiters,
}

/// The gate, until it is dropped.
#[derive(Debug)]
pub struct Pass<'a>(&'a Gate);

impl Gate {
    /// Waits for the gate.
    pub async fn enter(&self) -> Pass<'_> {
        self.waiters.until(|| (!self.is_taken.replace(true)).then_some(())).await;
        Pass(self)
    }
}

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        self.0.is_taken.set(false);
        self.0.waiters.wake();
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::Context;

    use super::*;

    #[test]
    fn a_value_waits_for_its_task() {
        let slot = Slot::default();
        let mut context = Context::from_waker(Waker::noop());
        let mut task = pin!(slot.wait());
        assert!(task.as_mut().poll(&mut context).is_pending());
        slot.settle(1);
        assert!(slot.is_settled());
        assert_eq!(task.as_mut().poll(&mut context), Poll::Ready(1));
        assert!(!slot.is_settled());
    }

    #[test]
    fn one_task_has_the_gate_and_one_that_leaves_stops_nobody() {
        let gate = Gate::default();
        let mut context = Context::from_waker(Waker::noop());
        let mut first = pin!(gate.enter());
        let Poll::Ready(pass) = first.as_mut().poll(&mut context) else { panic!("the gate is free") };
        let mut leaves = Box::pin(gate.enter());
        assert!(leaves.as_mut().poll(&mut context).is_pending());
        let mut last = pin!(gate.enter());
        assert!(last.as_mut().poll(&mut context).is_pending());
        drop((leaves, pass));
        assert!(last.as_mut().poll(&mut context).is_ready());
    }
}
