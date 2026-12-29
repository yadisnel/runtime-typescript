//! Microbenchmarks of awaiting in a coroutine: an empty body, a ready future with and
//! without the preemption check, `maybe_yield`, and a thread with the stack of a turn of rt, whose
//! guard page costs two `mprotect`.

#![cfg(target_os = "linux")]

#[path = "common/perf_tests.rs"]
mod perf_tests;

use rt_engine::engine::core::coroutine::coroutine::WithoutPreemptionCheck;
use rt_engine::engine::core::future::make_ready_future;
use rt_engine::engine::core::thread::{ThreadAttributes, async_with_attributes};
use rt_engine::engine::coroutine::maybe_yield::maybe_yield;

/// The fixture of the coroutine benchmarks; it holds no state.
#[derive(Default)]
#[allow(non_camel_case_types)]
pub struct coroutine_test {}

rt_engine::perf_test_c!(coroutine_test, empty, |_s| { Ok(()) });

rt_engine::perf_test_c!(coroutine_test, without_preemption_check, |_s| {
    WithoutPreemptionCheck::new(make_ready_future(())).await?;
    Ok(())
});

rt_engine::perf_test_c!(coroutine_test, ready, |_s| {
    make_ready_future(()).await?;
    Ok(())
});

rt_engine::perf_test_c!(coroutine_test, maybe_yield, |_s| {
    maybe_yield().await;
    Ok(())
});

rt_engine::perf_test_c!(coroutine_test, thread, |_s| {
    let attributes = ThreadAttributes { stack_size: 1 << 20, ..ThreadAttributes::default() };
    async_with_attributes(attributes, || ()).await?;
    Ok(())
});

pub(crate) fn main() {
    empty::register();
    without_preemption_check::register();
    ready::register();
    maybe_yield::register();
    thread::register();
    perf_tests::main();
}
