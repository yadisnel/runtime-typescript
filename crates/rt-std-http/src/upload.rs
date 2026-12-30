//! The body of a request that passes `limits.body`: its client waits until the program says how many bytes it
//! takes, and then the program waits for them, for the whole body or for each part as it comes.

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

/// How the program takes a body, with the most bytes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// When all of it is here.
    Whole(usize),
    /// Each part when it comes.
    Parts(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// All of the body has come.
    Whole,
    /// It never does.
    Broken,
}

#[derive(Debug, Default)]
struct State {
    /// What the program takes, once it says it.
    takes: Option<Takes>,
    /// The connection knows it.
    is_known: bool,
    /// The part that waits for the program, or what ended the body.
    body: Option<Arrived>,
    end: Option<End>,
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
        self.allow(Takes::Whole(max_body));
        poll_fn(|context| {
            let mut state = self.0.borrow_mut();
            if state.end.is_some() {
                return Poll::Ready(state.body.take().unwrap_or(Err(BAD_REQUEST)));
            }
            state.waits.wait(context);
            Poll::Pending
        })
        .await
    }

    /// Waits for the next bytes of a body of which the program takes up to `max_body`. There are none at its end.
    ///
    /// # Errors
    ///
    /// Those of [`Self::take`].
    pub async fn part(&self, max_body: usize) -> Arrived {
        self.allow(Takes::Parts(max_body));
        poll_fn(|context| {
            let mut state = self.0.borrow_mut();
            let part = state.body.take().filter(|part| part.as_ref().map_or(true, |bytes| !bytes.is_empty()));
            if let Some(part) = part {
                // The connection brings the next one.
                state.waits.wake();
                return Poll::Ready(part);
            }
            if let Some(end) = state.end {
                return Poll::Ready(if end == End::Whole { Ok(Vec::new()) } else { Err(BAD_REQUEST) });
            }
            state.waits.wait(context);
            Poll::Pending
        })
        .await
    }

    /// Only the first one counts.
    fn allow(&self, takes: Takes) {
        let mut state = self.0.borrow_mut();
        if state.takes.is_none() {
            state.takes = Some(takes);
            state.waits.wake();
        }
    }

    /// Whether the program takes the body in parts and has the ones that came.
    #[must_use]
    pub fn wants_part(&self) -> bool {
        let state = self.0.borrow();
        matches!(state.takes, Some(Takes::Parts(_))) && state.end.is_none() && state.body.is_none()
    }

    /// Gives the program a part of the body, which goes on.
    pub fn give_part(&self, part: Vec<u8>) {
        let mut state = self.0.borrow_mut();
        state.body = Some(Ok(part));
        state.waits.wake();
    }

    /// What the program takes, once it says it.
    pub fn poll_allowed(&self, context: &Context<'_>) -> Poll<Takes> {
        let mut state = self.0.borrow_mut();
        if let Some(takes) = state.takes.filter(|_| !state.is_known) {
            state.is_known = true;
            return Poll::Ready(takes);
        }
        state.waits.wait(context);
        Poll::Pending
    }

    /// Gives the program the end of the body, with what it does not have. Only the first one counts.
    pub fn give(&self, body: Arrived) {
        let mut state = self.0.borrow_mut();
        if state.end.is_none() {
            state.end = Some(if body.is_ok() { End::Whole } else { End::Broken });
            state.body = Some(match (state.body.take(), body) {
                (Some(Ok(mut part)), Ok(rest)) => {
                    part.extend(rest);
                    Ok(part)
                }
                (_, body) => body,
            });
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
        assert_eq!(upload.poll_allowed(&context), Poll::Ready(Takes::Whole(5)));
        assert!(!upload.wants_part());
        assert_eq!(upload.poll_allowed(&context), Poll::Pending);
        upload.give(Ok(b"abc".to_vec()));
        upload.give(Err(413));
        assert_eq!(now(taken), Poll::Ready(Ok(b"abc".to_vec())));
        // It is given once.
        assert_eq!(now(upload.take(5)), Poll::Ready(Err(BAD_REQUEST)));
    }

    #[test]
    fn the_parts_of_a_body_come_one_by_one() {
        let (upload, context) = (Upload::default(), Context::from_waker(Waker::noop()));
        assert!(!upload.wants_part());
        let mut first = Box::pin(upload.part(9));
        assert!(now(first.as_mut()).is_pending());
        assert_eq!(upload.poll_allowed(&context), Poll::Ready(Takes::Parts(9)));
        assert!(upload.wants_part());
        upload.give_part(b"abc".to_vec());
        assert!(!upload.wants_part());
        assert_eq!(now(first), Poll::Ready(Ok(b"abc".to_vec())));
        assert!(upload.wants_part());
        // It is asked once.
        assert!(now(upload.part(9)).is_pending());
        assert_eq!(upload.poll_allowed(&context), Poll::Pending);
        // The end comes with the part that nobody has taken.
        upload.give_part(b"def".to_vec());
        upload.give(Ok(b"gh".to_vec()));
        assert!(!upload.wants_part());
        assert_eq!(now(upload.part(9)), Poll::Ready(Ok(b"defgh".to_vec())));
        for _ in 0..2 {
            assert_eq!(now(upload.part(9)), Poll::Ready(Ok(Vec::new())));
        }
    }

    #[test]
    fn a_body_in_parts_that_breaks_has_a_status() {
        let upload = Upload::default();
        assert!(now(upload.part(9)).is_pending());
        upload.give_part(b"abc".to_vec());
        upload.give(Err(413));
        assert_eq!(now(upload.part(9)), Poll::Ready(Err(413)));
        assert_eq!(now(upload.part(9)), Poll::Ready(Err(BAD_REQUEST)));
    }

    #[test]
    fn a_body_that_does_not_come_has_a_status() {
        let upload = Upload::default();
        upload.give(Err(413));
        assert_eq!(now(upload.take(5)), Poll::Ready(Err(413)));
    }
}
