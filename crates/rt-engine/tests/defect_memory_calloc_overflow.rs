//! `calloc` whose `nmemb * size` overflows returns null, as the C standard requires, instead
//! of aborting the process.
#![allow(unsafe_code)]
#![cfg(all(target_os = "linux", not(engine_default_allocator)))]

rt_engine::use_engine_allocator!();

use rt_engine::engine::core::future::make_ready_future;
use rt_engine::engine_test_case;

use rt_engine::engine::core::memory::calloc;

engine_test_case!(calloc_size_overflow_returns_null, {
    // Read through a volatile so that the compiler cannot fold the call.
    // SAFETY: reading a local.
    let nmemb = unsafe { std::ptr::read_volatile(&usize::MAX) };
    let obj = std::hint::black_box(calloc(nmemb, 2));
    assert!(obj.is_null());
    make_ready_future(())
});
