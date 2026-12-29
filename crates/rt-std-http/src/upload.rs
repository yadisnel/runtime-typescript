//! The body of a request that passes `limits.body` (033 FR-009): its client waits until the program says how many bytes it
//! takes, and then the program waits for them.

use std::cell::RefCell;
use std::future::poll_fn;
use std::task::{Context, Poll};

use crate::waits::Waits;

/// The place of the upload among the things that its request keeps: it is the first one.
pub(crate) const PLACE: usize = 0;
/// The status of the answer to a request whose body did not come.
pub(crate) const BAD_REQUEST: u16 = 400;

/// The bytes, or the status of the answer that the client gets instead.
pub type Arrived = Result<Vec<u8>, u16>;

#[derive(Debug, Default)]
struct State {
    /// The most bytes that the program takes, until the connection knows it.
    allowed: Option<usize>,
    body: Option<Arrived>,
    /// The body has come or never does.
    is_over: bool,
    waits: Waits,
}

/// A body on its way from the connection to the program.
#[derive(Debug, Default)]
pub struct Upload(RefCell<State>);

impl Upload {
    /// Says that the program takes up to `max_body` bytes, and waits for them. They are given once.
    ///
    /// # Errors
    ///
    /// The status of the answer to a body that is longer, or that does not come.
    pub async fn take(&self, max_body: usize) -> Arrived {
        self.allow(max_body);
        poll_fn(|context| {
            let mut state = self.0.borrow_mut();
            if state.is_over {
                return Poll::Ready(state.body.take().unwrap_or(Err(BAD_REQUEST)));
            }
            state.waits.wait(context);
            Poll::Pending
        })
        .await
    }

    fn allow(&self, max_body: usize) {
        let mut state = self.0.borrow_mut();
        state.allowed.get_or_insert(max_body);
        state.waits.wake();
    }

    /// The most bytes that the program takes, once it says it.
    pub fn poll_allowed(&self, context: &Context<'_>) -> Poll<usize> {
        let mut state = self.0.borrow_mut();
        if let Some(max_body) = state.allowed.take() {
            return Poll::Ready(max_body);
        }
        state.waits.wait(context);
        Poll::Pending
    }

    /// Gives the program what has come. Only the first one counts.
    pub fn give(&self, body: Arrived) {
        let mut state = self.0.borrow_mut();
        if !std::mem::replace(&mut state.is_over, true) {
            state.body = Some(body);
        }
        state.waits.wake();
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::Waker;

    use super::*;

    fn now<T>(work: impl Future<Output = T>) -> Poll<T> {
        pin!(work).poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn a_body_comes_after_the_program_says_how_much_it_takes() {
        let (upload, context) = (Upload::default(), Context::from_waker(Waker::noop()));
        assert_eq!(upload.poll_allowed(&context), Poll::Pending);
        let mut taken = pin!(upload.take(5));
        assert!(now(taken.as_mut()).is_pending());
        assert_eq!(upload.poll_allowed(&context), Poll::Ready(5));
        assert_eq!(upload.poll_allowed(&context), Poll::Pending);
        upload.give(Ok(b"abc".to_vec()));
        upload.give(Err(413));
        assert_eq!(now(taken), Poll::Ready(Ok(b"abc".to_vec())));
        // It is given once.
        assert_eq!(now(upload.take(5)), Poll::Ready(Err(BAD_REQUEST)));
    }

    #[test]
    fn a_body_that_does_not_come_has_a_status() {
        let upload = Upload::default();
        upload.give(Err(413));
        assert_eq!(now(upload.take(5)), Poll::Ready(Err(413)));
    }
}
