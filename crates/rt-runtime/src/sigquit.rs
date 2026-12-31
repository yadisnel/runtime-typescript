//! What a process says when it gets `SIGQUIT` (`contracts/sigquit.md`): the stack of each core, which the
//! signal interrupts wherever it is, and then the requests that the core is answering. The process goes on.

use std::time::Instant;

use rt_engine::engine::core::future::ExceptionPtr;
use rt_engine::engine::core::reactor::print_with_backtrace;
use rt_engine::engine::core::signal::{handle_signal_on_every_shard, stop_handling_on_this_shard};

use crate::{core_id, requests};

/// `SIGQUIT` of `<signal.h>`.
const SIGQUIT: i32 = 3;

/// Writes the stack of this core in one line. It runs in the signal handler.
fn write_stack() {
    print_with_backtrace("rt: stack", true, false);
}

/// Writes the requests of this core. It runs between two tasks, so a core that is busy writes them when it ends its turn.
fn write_requests() {
    let requests = requests::report(Instant::now());
    rt_abi::console_entry::complain(&format!("rt: {}: {}", core_id(), requests.trim_end()));
}

/// Makes this core take the signal; every core calls it before the program runs.
///
/// # Errors
///
/// The error of the engine when it installs the handler.
pub(crate) fn install() -> Result<(), ExceptionPtr> {
    handle_signal_on_every_shard(SIGQUIT, write_stack, write_requests)
}

/// Ends what [`install`] started, before the thread of the core ends.
pub(crate) fn remove() {
    stop_handling_on_this_shard();
}
