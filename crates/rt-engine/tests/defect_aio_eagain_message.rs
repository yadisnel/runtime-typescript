//! When `io_setup(2)` fails with `EAGAIN`, the events asked for do not fit next to the ones the
//! machine's processes already hold under `/proc/sys/fs/aio-max-nr`. The message said that the
//! events asked for "exceed the capacity" (1024 against 65536) and asked for a limit of 1024: it
//! now gives the events in use and the limit that fits them.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use rt_engine::engine::core::linux_aio::aio_setup_eagain_message;

#[test]
fn the_message_counts_the_events_in_use() {
    assert_eq!(
        aio_setup_eagain_message("Resource temporarily unavailable", 1024, 65000, 65536),
        "Could not setup Async I/O: Resource temporarily unavailable. It needs 1024 events and 65000 of the 65536 \
         of /proc/sys/fs/aio-max-nr are in use. Set /proc/sys/fs/aio-max-nr to at least 66024."
    );
}
