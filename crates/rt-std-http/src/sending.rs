//! A body that a program gives in chunks: the program leaves one, and the connection takes it when it has
//! written the one before, so that a slow client stops the program and does not fill the memory.

use std::cell::RefCell;
use std::future::poll_fn;
use std::pin::pin;
use std::task::{Context, Poll};

use rt_abi::request_entry::{Left, begin_stream, end_stream, leave};

use crate::waits::Waits;

/// How a body ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// The program gave all of it.
    Whole,
    /// The program failed: the client has to see that it is not whole.
    Broken,
    /// Nobody takes it.
    Gone,
}

/// What the connection gets.
#[derive(Debug, PartialEq, Eq)]
pub enum Taken {
    /// Some bytes.
    Chunk(Vec<u8>),
    /// Nothing more; whether the body is whole.
    End(bool),
}

#[derive(Debug, Default)]
struct State {
    chunk: Option<Vec<u8>>,
    /// What goes after the last chunk of the program.
    last: Option<Vec<u8>>,
    end: Option<End>,
    waits: Waits,
}

/// A body on its way from the program to the connection.
#[derive(Debug)]
pub struct Sending {
    /// The request.
    id: i64,
    state: RefCell<State>,
}

impl Sending {
    /// The body of the answer to the request `id`, whose time does not count until [`Self::finish`].
    #[must_use]
    pub fn new(id: i64) -> Self {
        begin_stream(id);
        Self { id, state: RefCell::default() }
    }

    /// Leaves `chunk` for the connection once it has taken the one before; whether somebody takes it.
    pub async fn push(&self, chunk: Vec<u8>) -> bool {
        let mut chunk = Some(chunk);
        poll_fn(|context| {
            let mut state = self.state.borrow_mut();
            if state.end.is_some() {
                return Poll::Ready(false);
            }
            if state.chunk.is_some() {
                state.waits.wait(context);
                return Poll::Pending;
            }
            state.chunk = chunk.take().filter(|chunk| !chunk.is_empty());
            state.waits.wake();
            Poll::Ready(true)
        })
        .await
    }

    /// What `work` gives, or nothing when nobody takes the body any more.
    pub async fn while_taken<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        let mut work = pin!(work);
        poll_fn(|context| {
            let mut state = self.state.borrow_mut();
            if state.end.is_some() {
                return Poll::Ready(None);
            }
            state.waits.wait(context);
            drop(state);
            work.as_mut().poll(context).map(Some)
        })
        .await
    }

    /// `last` goes to the client after a whole body.
    pub fn end_with(&self, last: Vec<u8>) {
        self.state.borrow_mut().last = Some(last);
    }

    /// The program gives no more; `is_whole` when it gave all of the body.
    pub fn finish(&self, is_whole: bool) {
        self.end(if is_whole { End::Whole } else { End::Broken });
        end_stream(self.id);
    }

    /// Nobody takes more: the program knows it by the next chunk. An answer without a body, as that of a `HEAD`, does it.
    pub fn refuse(&self) {
        self.end(End::Gone);
    }

    /// The client has left: the program knows it also by the signal of its request.
    pub fn leave(&self) {
        self.refuse();
        leave(self.id, Left::Client);
    }

    /// Ends the body. The first reason counts.
    fn end(&self, end: End) {
        let mut state = self.state.borrow_mut();
        state.end.get_or_insert(end);
        state.waits.wake();
    }

    /// What goes to the client next.
    pub fn poll_take(&self, context: &Context<'_>) -> Poll<Taken> {
        let mut state = self.state.borrow_mut();
        if let Some(chunk) = state.chunk.take() {
            state.waits.wake();
            return Poll::Ready(Taken::Chunk(chunk));
        }
        if let Some(end) = state.end {
            let last = state.last.take().filter(|_| end == End::Whole);
            return Poll::Ready(last.map_or(Taken::End(end == End::Whole), Taken::Chunk));
        }
        state.waits.wait(context);
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    use std::task::Waker;

    use super::*;

    fn now<T>(work: impl Future<Output = T>) -> Poll<T> {
        pin!(work).poll(&mut Context::from_waker(Waker::noop()))
    }

    fn take(sending: &Sending) -> Poll<Taken> {
        sending.poll_take(&Context::from_waker(Waker::noop()))
    }

    #[test]
    fn a_chunk_waits_for_the_one_before() {
        let sending = Sending::new(0);
        assert_eq!(take(&sending), Poll::Pending);
        assert_eq!(now(sending.push(b"a".to_vec())), Poll::Ready(true));
        let mut second = pin!(sending.push(b"b".to_vec()));
        assert!(now(second.as_mut()).is_pending());
        assert_eq!(take(&sending), Poll::Ready(Taken::Chunk(b"a".to_vec())));
        assert_eq!(now(second), Poll::Ready(true));
        sending.finish(true);
        assert_eq!(take(&sending), Poll::Ready(Taken::Chunk(b"b".to_vec())));
        assert_eq!(take(&sending), Poll::Ready(Taken::End(true)));
    }

    #[test]
    fn a_work_for_the_body_ends_when_nobody_takes_it() {
        let sending = Sending::new(0);
        assert_eq!(now(sending.while_taken(async { 1 })), Poll::Ready(Some(1)));
        let mut work = pin!(sending.while_taken(std::future::pending::<()>()));
        assert!(now(work.as_mut()).is_pending());
        sending.refuse();
        assert_eq!(now(work), Poll::Ready(None));
    }

    #[test]
    fn an_empty_chunk_is_no_chunk() {
        let sending = Sending::new(0);
        assert_eq!(now(sending.push(Vec::new())), Poll::Ready(true));
        assert_eq!(take(&sending), Poll::Pending);
    }

    #[test]
    fn a_body_that_fails_is_not_whole() {
        let sending = Sending::new(0);
        sending.finish(false);
        assert_eq!(take(&sending), Poll::Ready(Taken::End(false)));
    }

    #[test]
    fn what_goes_last_follows_a_whole_body() {
        for (is_whole, expected) in [(true, Taken::Chunk(b"z".to_vec())), (false, Taken::End(false))] {
            let sending = Sending::new(0);
            sending.end_with(b"z".to_vec());
            assert_eq!(take(&sending), Poll::Pending);
            assert_eq!(now(sending.push(b"a".to_vec())), Poll::Ready(true));
            sending.finish(is_whole);
            assert_eq!(take(&sending), Poll::Ready(Taken::Chunk(b"a".to_vec())));
            assert_eq!(take(&sending), Poll::Ready(expected));
            assert_eq!(take(&sending), Poll::Ready(Taken::End(is_whole)));
        }
    }

    #[test]
    fn nobody_takes_a_chunk_when_the_client_has_left() {
        let sending = Sending::new(0);
        assert_eq!(now(sending.push(b"a".to_vec())), Poll::Ready(true));
        let mut second = pin!(sending.push(b"b".to_vec()));
        assert!(now(second.as_mut()).is_pending());
        sending.leave();
        assert_eq!(now(second), Poll::Ready(false));
        sending.finish(true);
        assert_eq!(now(sending.push(b"c".to_vec())), Poll::Ready(false));
    }
}
