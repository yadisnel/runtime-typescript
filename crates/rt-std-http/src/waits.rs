//! Who waits for a change of something of one core.

use std::task::{Context, Waker};

/// The tasks that wait.
#[derive(Debug, Default)]
pub(crate) struct Waits(Vec<Waker>);

impl Waits {
    /// Wakes the task of `context` at the next change.
    pub(crate) fn wait(&mut self, context: &Context<'_>) {
        if !self.0.iter().any(|waker| waker.will_wake(context.waker())) {
            self.0.push(context.waker().clone());
        }
    }

    /// Something has changed.
    pub(crate) fn wake(&mut self) {
        self.0.drain(..).for_each(Waker::wake);
    }
}
