//! What a shard and those that send it messages say to each other about ending its run of tasks.
//!
//! A message for a shard that runs tasks waits for their quota unless its sender asks it to stop, which costs a system
//! call and an interrupt of its CPU. A shard that is not running tasks polls its queues all the time, or sleeps and is
//! woken up in another way, so nobody has to ask it: the sender only leaves a note, and the shard looks at its queues once
//! more when it finds the note as it starts to run tasks.

use std::sync::atomic::{AtomicU8, Ordering, fence};

/// The shard polls its queues before it runs a task.
const POLLING: u8 = 0;
/// The shard runs tasks, and has read all that was sent before.
const RUNNING: u8 = 1;
/// A shard sent something since the reactor last polled its queues.
const ASKED: u8 = 2;

/// The request to a shard to poll its queues.
#[derive(Debug)]
pub(crate) struct PreemptRequest(AtomicU8);

impl PreemptRequest {
    pub(crate) const fn new() -> Self {
        Self(AtomicU8::new(POLLING))
    }

    /// Asks the shard to poll its queues, after a message was queued for it. Gives whether its run of tasks has to be
    /// interrupted, which the caller does: the first one that asks during a run.
    ///
    /// The caller queues, executes a full barrier and swaps; the shard swaps or stores, with a full barrier, and then
    /// reads its queues. Either the shard finds the message, or the caller sees the shard running.
    #[must_use]
    pub(crate) fn ask(&self) -> bool {
        fence(Ordering::SeqCst);
        self.0.swap(ASKED, Ordering::SeqCst) == RUNNING
    }

    /// Whether a request stands.
    pub(crate) fn is_asked(&self) -> bool {
        self.0.load(Ordering::SeqCst) == ASKED
    }

    /// The shard is about to poll its queues: what is queued after this asks again.
    #[inline]
    pub(crate) fn take_back(&self) {
        if self.0.load(Ordering::Relaxed) != POLLING {
            self.0.store(POLLING, Ordering::SeqCst);
            fence(Ordering::SeqCst);
        }
    }

    /// The shard is about to run tasks. Gives whether something was sent since it last polled its queues, which it then
    /// has to read first.
    #[inline]
    #[must_use]
    pub(crate) fn start_running(&self) -> bool {
        let was_asked = self.0.swap(RUNNING, Ordering::SeqCst) == ASKED;
        fence(Ordering::SeqCst);
        was_asked
    }
}

#[cfg(test)]
mod tests {
    use super::PreemptRequest;

    #[test]
    fn a_shard_that_polls_is_never_interrupted() {
        let request = PreemptRequest::new();
        assert!(!request.ask());
        assert!(!request.ask());
        request.take_back();
        assert!(!request.is_asked());
        assert!(!request.ask());
    }

    #[test]
    fn a_run_of_tasks_is_interrupted_once() {
        let request = PreemptRequest::new();
        assert!(!request.start_running());
        assert!(request.ask());
        assert!(request.is_asked());
        assert!(!request.ask());
        request.take_back();
        assert!(!request.start_running());
        assert!(request.ask());
    }

    #[test]
    fn what_was_sent_before_a_run_is_told_to_it() {
        let request = PreemptRequest::new();
        assert!(!request.ask());
        assert!(request.start_running());
        // The shard has read its queues, so what comes now interrupts it.
        assert!(request.ask());
    }
}
