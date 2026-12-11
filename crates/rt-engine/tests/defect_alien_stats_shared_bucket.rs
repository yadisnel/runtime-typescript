//! The allocation counters of threads that are not shards sit in 256 buckets. The bucket of a thread was its
//! `pthread_self()` modulo 256, but that value is the address of the thread's descriptor, at the same offset in every
//! thread's stack mapping, so every such thread took the same bucket and counted the others' allocations:
//! `alloc_test`'s `test_foreign_function_use_glibc_malloc` failed on musl when another thread allocated between its two
//! readings. Each thread now takes a bucket of its own on its first count.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use std::sync::{Arc, Barrier};

use rt_engine::engine::core::memory;

#[test]
fn a_thread_does_not_count_the_allocations_of_another() {
    let barrier = Arc::new(Barrier::new(2));
    let watching = Arc::clone(&barrier);
    let watcher = std::thread::spawn(move || {
        // A first allocation gives this thread its bucket before the reading.
        drop(std::hint::black_box(vec![0u8; 64]));
        let before = memory::stats().foreign_mallocs();
        watching.wait();
        watching.wait();
        memory::stats().foreign_mallocs() - before
    });
    let allocator = std::thread::spawn(move || {
        barrier.wait();
        let blocks: Vec<Vec<u8>> = (0..32).map(|n| vec![0u8; 64 + n]).collect();
        drop(std::hint::black_box(blocks));
        barrier.wait();
    });
    allocator.join().expect("the allocating thread ends");
    assert_eq!(
        watcher.join().expect("the watching thread ends"),
        0,
        "the watcher counted the other thread's mallocs"
    );
}
