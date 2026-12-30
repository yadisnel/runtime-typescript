//! Running a function on another core (002 FR-007): [`submit_to`] sends it through the engine's `smp` queues, and its
//! result comes back to the calling core.

use std::future::Future as StdFuture;

use rt_engine::engine::core::future::make_ready_future;
use rt_engine::engine::core::smp::Smp;

use crate::{CoreId, core_count};

/// The error of a core that stopped before it answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CoreStopped(String);

/// Runs `f` on `core` and returns a future of its result, which completes on the calling core.
///
/// # Panics
///
/// Outside a core thread, for a core the runtime does not have, and when the runtime stops before `core` answers.
pub fn submit_to<T: Send + 'static>(
    core: CoreId,
    f: impl FnOnce() -> T + Send + 'static,
) -> impl StdFuture<Output = T> {
    let answer = try_submit_to(core, f);
    async move {
        match answer.await {
            Ok(value) => value,
            Err(CoreStopped(why)) => panic!("submit_to: the runtime stopped before {core} answered: {why}"),
        }
    }
}

/// [`submit_to`], with an error when the runtime stops before `core` answers.
///
/// # Panics
///
/// Outside a core thread and for a core the runtime does not have.
pub(crate) fn try_submit_to<T: Send + 'static>(
    core: CoreId,
    f: impl FnOnce() -> T + Send + 'static,
) -> impl StdFuture<Output = Result<T, CoreStopped>> {
    let cores = core_count();
    assert!(core.0 < cores, "submit_to: {core} is not a core of the runtime, which has {cores}");
    let answer = Smp::submit_to(core.0, move || make_ready_future(f()));
    async move { answer.await.map_err(|error| CoreStopped(format!("{error:?}"))) }
}
