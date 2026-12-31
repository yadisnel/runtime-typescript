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

/// Work that one task does for all those that need it. Who comes meanwhile waits, and gets what it found or its error.
#[derive(Debug)]
pub struct Turn<E> {
    gate: Gate,
    /// How many times it failed, and the last error.
    failed: RefCell<(u64, Option<E>)>,
}

impl<E> Default for Turn<E> {
    fn default() -> Self {
        Self { gate: Gate::default(), failed: RefCell::new((0, None)) }
    }
}

impl<E: Clone> Turn<E> {
    /// What `known` gives, or what `make` does when nobody has made it yet.
    ///
    /// # Errors
    ///
    /// The one of `make`, of this task or of the one that it waited for.
    pub async fn take<T>(
        &self,
        known: impl Fn() -> Option<T>,
        make: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E> {
        if let Some(found) = known() {
            return Ok(found);
        }
        let before = self.failed.borrow().0;
        let _pass = self.gate.enter().await;
        if let Some(found) = known() {
            return Ok(found);
        }
        if let (times, Some(error)) = &*self.failed.borrow()
            && *times != before
        {
            return Err(error.clone());
        }
        let outcome = make.await;
        if let Err(error) = &outcome {
            let mut failed = self.failed.borrow_mut();
            *failed = (failed.0 + 1, Some(error.clone()));
        }
        outcome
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

    #[test]
    fn who_waits_for_a_turn_gets_what_it_found_or_its_error() {
        let (turn, slot, found) = (Turn::<&str>::default(), Slot::default(), Cell::new(None));
        let mut context = Context::from_waker(Waker::noop());
        for outcome in [Err("late"), Ok(7)] {
            let times = Cell::new(0);
            let make = || async {
                times.set(times.get() + 1);
                let given: Result<i32, &str> = slot.wait().await;
                given.inspect(|given| found.set(Some(*given)))
            };
            let mut first = pin!(turn.take(|| found.get(), make()));
            let mut second = pin!(turn.take(|| found.get(), make()));
            assert!(first.as_mut().poll(&mut context).is_pending());
            assert!(second.as_mut().poll(&mut context).is_pending());
            slot.settle(outcome);
            assert_eq!(first.as_mut().poll(&mut context), Poll::Ready(outcome));
            assert_eq!(second.as_mut().poll(&mut context), Poll::Ready(outcome));
            assert_eq!(times.get(), 1);
        }
    }
}
