//! Declares the build configurations of the engine for `check-cfg`, and turns on the guard pages of
//! engine thread stacks in builds with debug assertions. The engine links no C library besides the libc
//! (002 FR-004): gnutls, c-ares, DPDK and hwloc left with their features (FR-003).

use std::env;

const BUILD_CONFIG_CFGS: &[&str] = &[
    "no_exception_intercept",
    "engine_backtrace_unimplemented",
    "engine_build_shared_libs",
    "engine_debug",
    "engine_debug_allocations",
    "engine_debug_promise",
    "engine_debug_shared_ptr",
    "engine_default_allocator",
    "engine_enable_alloc_failure_injection",
    "engine_gate_holder_debug",
    "engine_have_asan_fiber_support",
    "engine_heapprof",
    "engine_semaphore_debug",
    "engine_shuffle_task_queue",
    "engine_task_backtrace",
    "engine_task_histogram",
    "engine_testing_with_networking",
    "engine_thread_stack_guards",
    "engine_type_erase_more",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // `engine_asan_enabled`: set by the builder (RUSTFLAGS="--cfg engine_asan_enabled") for a
    // build with `-Zsanitizer=address`, which has no stable cfg of its own.
    println!("cargo::rustc-check-cfg=cfg(engine_asan_enabled)");
    // The other build configurations (`engine_debug`, `engine_thread_stack_guards`,
    // `no_exception_intercept`, ...), set the same way with RUSTFLAGS="--cfg <name>".
    for name in BUILD_CONFIG_CFGS {
        println!("cargo::rustc-check-cfg=cfg({name})");
    }
    // Builds with debug assertions (tests and development builds) put a guard page under every
    // engine thread stack, as Seastar does in its debug modes: an overflow then faults on the
    // guard instead of writing into the heap below the stack.
    if env::var("DEBUG").is_ok_and(|debug| debug != "false" && debug != "0") {
        println!("cargo:rustc-cfg=engine_thread_stack_guards");
    }
}
