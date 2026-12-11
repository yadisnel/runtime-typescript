//! The engine of rt, copied from TeselaDB: a shared-nothing, thread-per-core asynchronous runtime and the
//! services built on it.
//!
//! The engine runs on Linux only: it is built on epoll, io_uring, linux-aio, `accept4` and ELF
//! thread-local sections, and links no C library besides the libc. On every other target the crate
//! is empty.
//!
#![cfg_attr(
    target_os = "linux",
    doc = r"Everything lives under [`engine`]. The runtime starts one OS thread per CPU core (a *shard*),
each with its own reactor, task queues, timers, memory allocator and I/O queues. Shards share
no mutable state: work moves between them by message passing
([`engine::core::smp`]), and per-shard copies of a service are kept with
[`engine::core::sharded`]. Inside a shard, code is cooperative: futures and coroutines run on
the reactor until they yield, so they must not block the thread.

A program allocates through the engine's per-core allocator ([`engine::core::memory`]) when its
root invokes [`use_engine_allocator!`]; a build with `--cfg engine_default_allocator` installs the
system allocator there instead."
)]
// The engine is a runtime over raw system interfaces (syscalls, io_uring rings, its own memory
// allocator); every `unsafe` block carries a `// SAFETY:` comment.
#![allow(unsafe_code)]
#![warn(missing_docs)]

#[cfg(target_os = "linux")]
pub mod engine;

/// The global allocator that [`use_engine_allocator!`] installs: the engine's per-core allocator, or
/// the system allocator in a build with the `engine_default_allocator` configuration.
#[cfg(all(target_os = "linux", not(engine_default_allocator)))]
pub use engine::core::memory::EngineAllocator as GlobalAllocator;
/// The global allocator that [`use_engine_allocator!`] installs: the system allocator, because this
/// build has the `engine_default_allocator` configuration.
#[cfg(all(target_os = "linux", engine_default_allocator))]
pub use std::alloc::System as GlobalAllocator;

/// Installs the engine's allocator in the program that invokes it, at the root of an executable
/// (002 FR-006): the Rust global allocator and, with glibc, the C `malloc` family under its C names
/// and glibc's internal aliases, so that C callers allocate from the cores' memory too. With musl
/// the C names stay musl's (a static executable has no loader to find the functions they would
/// hide). The library installs nothing: a program that links the engine without this macro, such
/// as the compiler or the CLI, keeps the system allocator.
#[macro_export]
macro_rules! use_engine_allocator {
    () => {
        #[cfg(target_os = "linux")]
        #[global_allocator]
        static RT_ENGINE_GLOBAL_ALLOCATOR: $crate::GlobalAllocator = $crate::GlobalAllocator;

        $crate::__engine_c_allocator!();
    };
}

/// The C `malloc` family of [`use_engine_allocator!`]: the engine's functions under their C names and
/// glibc's internal aliases, with glibc and the engine's own allocator.
#[cfg(all(target_os = "linux", target_env = "gnu", not(engine_default_allocator)))]
#[doc(hidden)]
#[macro_export]
macro_rules! __engine_c_allocator {
    () => {
        const _: () = {
            #[unsafe(no_mangle)]
            extern "C" fn malloc(n: usize) -> *mut ::std::ffi::c_void {
                $crate::engine::core::memory::malloc(n)
            }
            #[unsafe(no_mangle)]
            extern "C" fn __libc_malloc(n: usize) -> *mut ::std::ffi::c_void {
                $crate::engine::core::memory::malloc(n)
            }
            #[unsafe(no_mangle)]
            extern "C" fn free(p: *mut ::std::ffi::c_void) {
                $crate::engine::core::memory::c_free(p)
            }
            #[unsafe(no_mangle)]
            extern "C" fn __libc_free(p: *mut ::std::ffi::c_void) {
                $crate::engine::core::memory::c_free(p)
            }
            #[unsafe(no_mangle)]
            extern "C" fn cfree(p: *mut ::std::ffi::c_void) {
                $crate::engine::core::memory::c_free(p)
            }
            #[unsafe(no_mangle)]
            extern "C" fn __libc_cfree(p: *mut ::std::ffi::c_void) {
                $crate::engine::core::memory::c_free(p)
            }
            #[unsafe(no_mangle)]
            extern "C" fn calloc(n: usize, size: usize) -> *mut ::std::ffi::c_void {
                $crate::engine::core::memory::calloc(n, size)
            }
            #[unsafe(no_mangle)]
            extern "C" fn __libc_calloc(n: usize, size: usize) -> *mut ::std::ffi::c_void {
                $crate::engine::core::memory::calloc(n, size)
            }
            #[unsafe(no_mangle)]
            extern "C" fn memalign(align: usize, size: usize) -> *mut ::std::ffi::c_void {
                $crate::engine::core::memory::memalign(align, size)
            }
            #[unsafe(no_mangle)]
            extern "C" fn __libc_memalign(align: usize, size: usize) -> *mut ::std::ffi::c_void {
                $crate::engine::core::memory::memalign(align, size)
            }
            #[unsafe(no_mangle)]
            extern "C" fn aligned_alloc(align: usize, size: usize) -> *mut ::std::ffi::c_void {
                $crate::engine::core::memory::aligned_alloc(align, size)
            }
            #[unsafe(no_mangle)]
            extern "C" fn malloc_trim(pad: usize) -> ::std::ffi::c_int {
                $crate::engine::core::memory::malloc_trim(pad)
            }
            /// # Safety
            /// The C contract of `realloc`.
            #[unsafe(no_mangle)]
            unsafe extern "C" fn realloc(
                p: *mut ::std::ffi::c_void,
                size: usize,
            ) -> *mut ::std::ffi::c_void {
                // SAFETY: the caller keeps the C contract, which the engine's function shares.
                unsafe { $crate::engine::core::memory::realloc(p, size) }
            }
            /// # Safety
            /// The C contract of `__libc_realloc`.
            #[unsafe(no_mangle)]
            unsafe extern "C" fn __libc_realloc(
                p: *mut ::std::ffi::c_void,
                size: usize,
            ) -> *mut ::std::ffi::c_void {
                // SAFETY: the caller keeps the C contract, which the engine's function shares.
                unsafe { $crate::engine::core::memory::realloc(p, size) }
            }
            /// # Safety
            /// The C contract of `posix_memalign`.
            #[unsafe(no_mangle)]
            unsafe extern "C" fn posix_memalign(
                out: *mut *mut ::std::ffi::c_void,
                align: usize,
                size: usize,
            ) -> ::std::ffi::c_int {
                // SAFETY: the caller keeps the C contract, which the engine's function shares.
                unsafe { $crate::engine::core::memory::c_posix_memalign(out, align, size) }
            }
            /// # Safety
            /// The C contract of `__libc_posix_memalign`.
            #[unsafe(no_mangle)]
            unsafe extern "C" fn __libc_posix_memalign(
                out: *mut *mut ::std::ffi::c_void,
                align: usize,
                size: usize,
            ) -> ::std::ffi::c_int {
                // SAFETY: the caller keeps the C contract, which the engine's function shares.
                unsafe { $crate::engine::core::memory::c_posix_memalign(out, align, size) }
            }
            /// # Safety
            /// The C contract of `malloc_usable_size`.
            #[unsafe(no_mangle)]
            unsafe extern "C" fn malloc_usable_size(p: *mut ::std::ffi::c_void) -> usize {
                // SAFETY: the caller keeps the C contract, which the engine's function shares.
                unsafe { $crate::engine::core::memory::malloc_usable_size(p) }
            }
        };
    };
}

/// Nothing: with musl, or with the system allocator, the C names stay the C library's.
#[cfg(not(all(target_os = "linux", target_env = "gnu", not(engine_default_allocator))))]
#[doc(hidden)]
#[macro_export]
macro_rules! __engine_c_allocator {
    () => {};
}
