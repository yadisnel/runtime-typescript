//! Where the stack of the current thread starts, which the conservative scan (011 FR-004) and the stacks of errors (005
//! FR-007) need. The C library knows it.

use std::ffi::c_void;

use rt_gc::Heap;

/// The highest address of the stack of the current thread.
#[cfg(target_os = "linux")]
fn thread_stack_base() -> *const u8 {
    /// `pthread_attr_t`: at most 64 bytes, with the alignment of a pointer, in glibc and musl on both targets.
    #[repr(C)]
    struct Attributes([u64; 8]);

    unsafe extern "C" {
        fn pthread_self() -> *mut c_void;
        fn pthread_getattr_np(thread: *mut c_void, attributes: *mut Attributes) -> i32;
        fn pthread_attr_getstack(attributes: *const Attributes, start: *mut *mut c_void, size: *mut usize) -> i32;
        fn pthread_attr_destroy(attributes: *mut Attributes) -> i32;
    }

    let mut attributes = Attributes([0; 8]);
    let (mut start, mut size) = (std::ptr::null_mut(), 0);
    // SAFETY: the attributes have room for the C type and are read only after the call that fills them succeeded.
    let found = unsafe {
        pthread_getattr_np(pthread_self(), &raw mut attributes) == 0 && {
            let read = pthread_attr_getstack(&raw const attributes, &raw mut start, &raw mut size) == 0;
            pthread_attr_destroy(&raw mut attributes);
            read
        }
    };
    assert!(found, "rt: the C library does not say where the stack of the thread is");
    start.cast::<u8>().wrapping_add(size)
}

/// The highest address of the stack of the current thread.
#[cfg(target_os = "macos")]
fn thread_stack_base() -> *const u8 {
    unsafe extern "C" {
        fn pthread_self() -> *mut c_void;
        fn pthread_get_stackaddr_np(thread: *mut c_void) -> *mut c_void;
    }
    // SAFETY: two functions without conditions, on the current thread.
    unsafe { pthread_get_stackaddr_np(pthread_self()) }.cast_const().cast()
}

/// Makes the stack of the current thread the one the heap of the core reads.
pub fn use_thread_stack() {
    // SAFETY: the code runs on the stack of its thread, which ends at that address.
    unsafe { Heap::set_stack(thread_stack_base()) };
}
