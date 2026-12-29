//! The operations of the native modules (010 `contracts/api-rt-abi-calls.md`) as tasks of a core.

use rt_abi::calls::{Ended, finish, unless_cancelled};

use crate::spawn;
use crate::turns::run_microtasks;

/// Runs `operation` in a task and ends the call `id` with what it gives. The operation is dropped where it is when the call
/// is cancelled or its request ends.
pub fn run(id: i64, operation: impl Future<Output = Ended> + 'static) {
    spawn(async move {
        if let Some(ended) = unless_cancelled(id, operation).await
            && finish(id, ended)
        {
            run_microtasks();
        }
    });
}
