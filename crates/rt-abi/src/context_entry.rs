//! The number that a program gives to its running code, which what goes on after its `await`s keeps (053 FR-004).

use crate::entry::{EntryPoint, named};
use crate::turns;

/// The number of the running code; 0 when nothing gave it another.
#[unsafe(no_mangle)]
pub extern "C" fn rt_task_context() -> i64 {
    turns::context()
}

/// Gives the running code the number `context`, and gives the one it had. What waits already keeps its own.
#[unsafe(no_mangle)]
pub extern "C" fn rt_task_context_set(context: i64) -> i64 {
    turns::replace_context(context)
}

/// The functions of this module.
pub(crate) fn context_entry_points() -> impl Iterator<Item = EntryPoint> {
    named![rt_task_context, rt_task_context_set].into_iter()
}
