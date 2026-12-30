//! A signal that the kernel gives to a thread without a reactor reaches the one that handles it. Before, it was logged and
//! lost, so a process with a thread of its own could miss its SIGTERM.
#![cfg(target_os = "linux")]
// This file calls libc directly; the `unsafe` block states why it is sound in a `// SAFETY:` comment.
#![allow(unsafe_code)]

rt_engine::use_engine_allocator!();

use std::cell::RefCell;

use rt_engine::engine::core::future::Promise;
use rt_engine::engine::core::shared_ptr::make_lw_shared;
use rt_engine::engine::core::signal::handle_signal;
use rt_engine::engine::util::noncopyable_function::NoncopyableFunction;
use rt_engine::engine_test_case;

const SIGHUP: i32 = 1;

unsafe extern "C" {
    fn raise(sig: i32) -> i32;
}

engine_test_case!(a_signal_of_a_thread_without_a_reactor_is_handled, {
    let signaled = make_lw_shared(RefCell::new(Promise::<()>::new()));
    let handled = signaled.clone();
    handle_signal(
        SIGHUP,
        NoncopyableFunction::<fn()>::new(move || handled.borrow_mut().set_value(())),
        false,
    )
    .expect("handle_signal");
    // The handler was set above, which leaves the signal unblocked in this thread, and the new one is born so.
    // SAFETY: a plain call that sends the signal to the thread that makes it.
    let sent = std::thread::spawn(|| unsafe { raise(SIGHUP) }).join().expect("the thread");
    assert_eq!(sent, 0);
    signaled.borrow_mut().get_future()
});
