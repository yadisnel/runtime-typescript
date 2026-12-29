//! The operations of the native modules (010 `contracts/api-rt-abi-calls.md`) as tasks of a core.

use std::future::poll_fn;
use std::pin::pin;
use std::task::Poll;

use rt_abi::calls::{Cancelled, Ended, finish};

use crate::spawn;
use crate::turns::run_microtasks;

/// Runs `operation` in a task and ends the call `id` with what it gives. The operation is dropped where it is when the call
/// is cancelled or its request ends.
pub fn run(id: i64, operation: impl Future<Output = Ended> + 'static) {
    spawn(async move {
        let (mut operation, mut cancelled) = (pin!(operation), pin!(Cancelled(id)));
        let ended = poll_fn(|context| {
            if let Poll::Ready(ended) = operation.as_mut().poll(context) {
                return Poll::Ready(Some(ended));
            }
            cancelled.as_mut().poll(context).map(|()| None)
        });
        if let Some(ended) = ended.await
            && finish(id, ended)
        {
            run_microtasks();
        }
    });
}
