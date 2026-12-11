//! The engine's modules that the standard library uses stay public in `rt-engine` (002 FR-025): this crate, outside
//! the engine, names one public item of each, so a module made private stops this test from compiling.

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

/// The full name of `T`, which must come from `module`.
fn assert_from<T: ?Sized>(module: &str) {
    let name = std::any::type_name::<T>();
    assert!(name.contains(module), "{name} is not from {module}");
}

#[test]
fn http_server_and_client() {
    assert_from::<rt_engine::engine::http::httpd::httpd::HttpServerControl>("::http::httpd");
    assert_from::<rt_engine::engine::http::client::experimental::Client>("::http::client");
}

#[test]
fn websocket_server() {
    assert_from::<rt_engine::engine::websocket::server::websocket::Server>("::websocket::server");
}

#[test]
fn metrics_and_prometheus() {
    assert_from::<rt_engine::engine::core::metrics::SkipWhenEmpty>("::core::metrics");
    assert_from::<rt_engine::engine::core::prometheus::Config>("::core::prometheus");
}

#[test]
fn log() {
    assert_from::<rt_engine::engine::util::log::Logger>("::util::log");
}

#[test]
fn file_streams() {
    assert_from::<rt_engine::engine::core::fstream::FileInputStreamHistory>("::core::fstream");
}

#[test]
fn semaphores_gates_and_queues() {
    assert_from::<rt_engine::engine::core::semaphore::Semaphore>("::core::semaphore");
    assert_from::<rt_engine::engine::core::gate::Gate>("::core::gate");
    assert_from::<rt_engine::engine::core::queue::Queue<u32>>("::core::queue");
}

#[test]
fn sharded_smp_and_alien() {
    assert_from::<rt_engine::engine::core::sharded::NoShardedInstanceException>("::core::sharded");
    assert_from::<rt_engine::engine::core::smp::Smp>("::core::smp");
    let run_on_shard: fn(u32, fn()) -> bool = rt_engine::engine::core::alien::run_on_shard::<fn()>;
    assert!(!run_on_shard(0, || {}), "no shard runs in this test, so nothing is sent");
}
