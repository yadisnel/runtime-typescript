//! With glibc the engine replaces the C `malloc` family in the process, so C callers allocate from
//! the shard's pools (002 FR-004). A static musl executable has no loader to hide musl's
//! functions, so there the C names stay musl's; this file runs with glibc only.
#![cfg(all(target_os = "linux", target_env = "gnu", not(engine_default_allocator)))]
// This file calls unsafe engine interfaces directly; every `unsafe` block states why it is
// sound in a `// SAFETY:` comment.
#![allow(unsafe_code)]

rt_engine::use_engine_allocator!();

use std::ffi::c_void;

use rt_engine::engine_thread_test_case;

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn malloc_usable_size(p: *mut c_void) -> usize;
    fn malloc_trim(pad: usize) -> i32;
    fn realloc(p: *mut c_void, size: usize) -> *mut c_void;
}

engine_thread_test_case!(malloc_family_uses_the_shard_allocator, {
    // SAFETY: plain allocation calls, each pointer freed once.
    unsafe {
        let p = malloc(100);
        assert!(!p.is_null());
        assert!(malloc_usable_size(p) >= 100);
        let q = realloc(p, 10_000);
        assert!(malloc_usable_size(q) >= 10_000);
        free(q);
        assert_eq!(malloc_usable_size(std::ptr::null_mut()), 0);
        assert!(malloc_trim(0) >= 0);
    }
});
