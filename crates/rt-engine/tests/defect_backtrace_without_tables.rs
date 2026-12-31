//! Defect: the backtrace of a signal handler ended in the interrupted code when that code has no unwind tables, as the
//! vDSO of arm64, and did not say any call of the program. It goes on with the registers of the interrupted code, and
//! only when the unwinder did not pass it.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use rt_engine::engine::util::backtrace::{backtrace_with, decorate};
use rt_engine::engine::util::interrupted::{Interrupted, in_handler, set_caller_walk};

const LINK: usize = 0x1_0001;
const FRAME: usize = 0x2_0001;

/// Gives the link register and the frame pointer as if they were the calls.
fn registers(_stack: usize, link: usize, frame: usize, visit: &mut dyn FnMut(usize) -> bool) {
    let _ = visit(link) && visit(frame);
}

/// The return addresses that a backtrace gives in a handler that interrupted `ip`.
#[inline(never)]
fn addresses(ip: Option<usize>, incremental: bool) -> Vec<usize> {
    let mut found = Vec::with_capacity(128);
    let at = ip.map(|ip| Interrupted { ip, stack: 0, link: LINK, frame: FRAME });
    in_handler(at, || {
        backtrace_with(|frame| found.push(frame.so.begin + frame.addr + 1), incremental);
    });
    found
}

#[test]
fn an_address_before_the_executable_is_of_no_object() {
    let frame = decorate(8);
    assert_eq!((frame.so.begin, frame.addr), (0, 8));
}

#[test]
fn a_backtrace_goes_on_through_interrupted_code_without_tables() {
    set_caller_walk(registers);
    for incremental in [false, true] {
        let [plain, unknown] = [None, Some(LINK + 8)].map(|ip| addresses(ip, incremental));
        let count = plain.len();
        assert!(count > 2, "{plain:x?}");
        // The unwinder never got to the interrupted code.
        assert_eq!(unknown[count..], [LINK + 8, LINK, FRAME], "{unknown:x?}");

        let [passed, last] =
            [plain[count - 2], plain[count - 1]].map(|ip| addresses(Some(ip), incremental));
        // It went through that code with its tables.
        assert_eq!(passed.len(), count, "{passed:x?}");
        // It ended there.
        assert_eq!(last[count - 1..], [plain[count - 1], LINK, FRAME], "{last:x?}");
    }
    assert_eq!(
        addresses(None, false).len(),
        addresses(None, true).len(),
        "nothing is left of a handler that ended"
    );
}
