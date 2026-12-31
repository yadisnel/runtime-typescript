//! Whether a debugger traces the process: what the runtime says, and nothing before it does.

use std::sync::atomic::{AtomicBool, Ordering};

use rt_abi::debugger::set_traced;
use rt_abi::entry::rt_debugger_attached;

static IS_TRACED: AtomicBool = AtomicBool::new(false);

#[test]
fn a_debugger_is_there_while_the_runtime_says_so() {
    assert!(!rt_debugger_attached(), "nobody has said it");
    set_traced(|| IS_TRACED.load(Ordering::Relaxed));
    for is_traced in [true, false] {
        IS_TRACED.store(is_traced, Ordering::Relaxed);
        assert_eq!(rt_debugger_attached(), is_traced);
    }
}
