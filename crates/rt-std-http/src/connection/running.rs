//! How many requests of a connection run.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::task::{Context, Waker};

/// The requests that run, and the task that waits until they are fewer.
#[derive(Debug, Default)]
pub(crate) struct Count {
    running: Cell<usize>,
    waits: RefCell<Option<Waker>>,
}

impl Count {
    /// Whether fewer than `limit` run. When they are more, the task of `context` is woken as one ends.
    pub(crate) fn is_under(&self, limit: usize, context: &Context<'_>) -> bool {
        let is_under = self.running.get() < limit;
        if !is_under {
            self.waits.replace(Some(context.waker().clone()));
        }
        is_under
    }
}

/// One of the requests that run, until the program has nothing more to do for it.
pub(crate) struct Running(Rc<Count>);

impl Running {
    pub(crate) fn new(count: &Rc<Count>) -> Self {
        count.running.set(count.running.get() + 1);
        Self(Rc::clone(count))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.running.set(self.0.running.get() - 1);
        let waits = self.0.waits.take();
        if let Some(task) = waits {
            task.wake();
        }
    }
}
