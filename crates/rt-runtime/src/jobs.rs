//! The slow work of compiled code (046 FR-004), on the blocking pool.

use rt_abi::jobs::{Host, Work, end, set_host};

use crate::{spawn, spawn_blocking};

/// Gives the slow work its host, before the cores start.
pub(crate) fn install() {
    set_host(Host { start });
}

/// The code that waits for the work goes on in a turn of its own owner.
fn start(id: i64, work: Work) {
    let ended = spawn_blocking(work);
    spawn(async move {
        end(id, ended.await.map_err(|error| error.to_string()), crate::turns::run_microtasks);
    });
}
