//! What the jobs of the native code of a program need (060 FR-003): the blocking pool and the tasks of the core.

use rt_abi::ffi_entry::{Host, Ran, set_host};

use crate::{BlockingError, spawn, spawn_blocking};

/// Gives the jobs their host, before the cores start.
pub(crate) fn install() {
    set_host(Host { blocking, spawn: |task| spawn(task), run_microtasks: crate::turns::run_microtasks });
}

fn blocking(work: Box<dyn FnOnce() + Send>) -> Ran {
    let ran = spawn_blocking(work);
    Box::pin(async move { ran.await.map_err(|error: BlockingError| error.to_string()) })
}
