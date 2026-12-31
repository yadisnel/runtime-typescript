//! Running a function on another core: [`submit_to`] sends it through the engine's `smp` queues, and its
//! result comes back to the calling core.

use std::future::Future as StdFuture;

use rt_engine::engine::core::future::make_ready_future;
use rt_engine::engine::core::smp::{Smp, SmpSubmitToOptions};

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
    let answer = submit_with(SmpSubmitToOptions::default(), core, f);
    async move {
        match answer.await {
            Ok(value) => value,
            Err(CoreStopped(why)) => panic!("submit_to: the runtime stopped before {core} answered: {why}"),
        }
    }
}

/// Runs `f` on `core` for a core that goes on without its answer, which does not interrupt the code that runs. The future
/// says whether the runtime stopped before `core` ran it.
///
/// # Panics
///
/// Outside a core thread and for a core the runtime does not have.
pub(crate) fn notify(
    core: CoreId,
    f: impl FnOnce() + Send + 'static,
) -> impl StdFuture<Output = Result<(), CoreStopped>> {
    submit_with(SmpSubmitToOptions::default().detached(), core, f)
}

fn submit_with<T: Send + 'static>(
    options: SmpSubmitToOptions,
    core: CoreId,
    f: impl FnOnce() -> T + Send + 'static,
) -> impl StdFuture<Output = Result<T, CoreStopped>> {
    let cores = core_count();
    assert!(core.0 < cores, "submit_to: {core} is not a core of the runtime, which has {cores}");
    let answer = Smp::submit_to_with(core.0, options, move || make_ready_future(f()));
    async move { answer.await.map_err(|error| CoreStopped(format!("{error:?}"))) }
}
