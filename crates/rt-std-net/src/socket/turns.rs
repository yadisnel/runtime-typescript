//! The order of the operations on one direction of a connection: each one starts when the one before it ends.

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::task::{Poll, Waker};

/// The turns of a direction, given in the order that they are asked for.
#[derive(Debug, Default)]
pub(crate) struct Turns {
    given: Cell<u64>,
    /// The turn that may go on.
    current: Cell<u64>,
    waiting: RefCell<Vec<Waker>>,
}

/// A turn. Dropping it gives way to the next one.
#[derive(Debug)]
pub(crate) struct Turn<'a>(&'a Turns);

impl Turns {
    /// Waits for the operations that asked before. Whoever asks waits until it has the turn: one that goes away would stop
    /// those after it.
    pub(crate) async fn next(&self) -> Turn<'_> {
        let own = self.given.get();
        self.given.set(own + 1);
        poll_fn(|context| {
            if self.current.get() == own {
                return Poll::Ready(());
            }
            self.waiting.borrow_mut().push(context.waker().clone());
            Poll::Pending
        })
        .await;
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.current.set(self.0.current.get() + 1);
        self.0.waiting.take().into_iter().for_each(Waker::wake);
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::Context;

    use super::*;

    #[test]
    fn turns_go_in_the_order_of_their_requests() {
        let turns = Turns::default();
        let mut context = Context::from_waker(Waker::noop());
        let mut first = pin!(turns.next());
        let Poll::Ready(turn) = first.as_mut().poll(&mut context) else { panic!("nobody goes before") };
        let (mut second, mut third) = (pin!(turns.next()), pin!(turns.next()));
        assert!(second.as_mut().poll(&mut context).is_pending());
        assert!(third.as_mut().poll(&mut context).is_pending());
        drop(turn);
        assert!(third.as_mut().poll(&mut context).is_pending(), "the second one goes before");
        let Poll::Ready(turn) = second.as_mut().poll(&mut context) else { panic!("its turn") };
        drop(turn);
        assert!(third.as_mut().poll(&mut context).is_ready());
    }
}
