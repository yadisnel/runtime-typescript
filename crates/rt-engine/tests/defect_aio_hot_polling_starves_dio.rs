//! The epoll backend hot-polls the AIO ring while a disk request is in flight, so a pinned reactor never gives up its
//! CPU. On Linux 6.6 and later (EEVDF, no `sched_wakeup_granularity_ns`) the kernel task that completes a direct write
//! waited for that CPU for seconds: `file_io_test`'s `test1` hung in 8 of 40 runs with the reactor pinned and in 0 of
//! 40 unpinned, and a hung run finished as soon as the process was stopped for half a second. The engine stopped hot
//! polling only when it read a high granularity and took a missing knob for 0; a missing knob now stops the hot
//! polling of disk I/O, and the reactor sleeps on the AIO eventfd.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use rt_engine::engine::core::reactor::{HotPolling, hot_polling_for};

#[test]
fn a_kernel_without_the_granularity_knob_does_not_hot_poll_disk_io() {
    assert_eq!(hot_polling_for(None), HotPolling::StopAio);
}

#[test]
fn a_high_granularity_stops_all_hot_polling() {
    assert_eq!(hot_polling_for(Some(15_000_000)), HotPolling::StopAll);
    assert_eq!(hot_polling_for(Some(24_000_000)), HotPolling::StopAll);
}

#[test]
fn a_low_granularity_keeps_the_polling() {
    assert_eq!(hot_polling_for(Some(3_000_000)), HotPolling::Keep);
    assert_eq!(hot_polling_for(Some(14_999_999)), HotPolling::Keep);
}
