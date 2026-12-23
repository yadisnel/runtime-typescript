//! The bounds of the stack of the current thread. The conservative scan (011 FR-004) and the stacks of errors (005
//! FR-007) need where it starts, and the recursions how much of it is left (005 FR-018). The C library knows them.

use std::cell::Cell;
use std::ffi::c_void;

use rt_gc::{Heap, core_ctx};

use crate::{backtrace, symbolize, trace};

/// The bytes that the last call of a recursion leaves for the runtime functions, which do not look at the stack.
const RESERVE: usize = 64 << 10;
/// How far under its lowest address an access is still an overflow of the stack: a call can jump over the first page.
const REACH: usize = 1 << 20;

thread_local! {
    /// The lowest address of the stack in use; 0 when nobody said it.
    static LOWEST: Cell<usize> = const { Cell::new(0) };
}

/// The stack of a thread, which grows down from `base` to `lowest`.
struct Bounds {
    lowest: usize,
    base: *const u8,
}

#[cfg(target_os = "linux")]
mod system {
    use std::ffi::{CStr, c_char, c_void};

    use super::Bounds;

    /// `pthread_attr_t`: at most 64 bytes, with the alignment of a pointer, in glibc and musl on both targets.
    #[repr(C)]
    struct Attributes([u64; 8]);

    /// `struct rlimit`.
    #[repr(C)]
    struct Limit {
        current: u64,
        maximum: u64,
    }

    const RLIMIT_STACK: i32 = 3;
    const AT_EXECFN: u64 = 31;
    /// What a main thread without a limit counts with: the usual limit.
    const UNLIMITED: usize = 8 << 20;

    unsafe extern "C" {
        fn getpid() -> i32;
        fn gettid() -> i32;
        fn getauxval(kind: u64) -> u64;
        fn getrlimit(resource: i32, limit: *mut Limit) -> i32;
        fn pthread_self() -> *mut c_void;
        fn pthread_getattr_np(thread: *mut c_void, attributes: *mut Attributes) -> i32;
        fn pthread_attr_getstack(attributes: *const Attributes, start: *mut *mut c_void, size: *mut usize) -> i32;
        fn pthread_attr_destroy(attributes: *mut Attributes) -> i32;
    }

    pub(super) fn bounds() -> Bounds {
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
        let base = start.cast::<u8>().wrapping_add(size).cast_const();
        // SAFETY: two functions without conditions.
        let is_main = unsafe { getpid() == gettid() };
        // The stack of the main thread grows on demand, and musl gives only the part in use.
        let lowest = if is_main { lowest_of_main(base.addr()) } else { start.addr() };
        Bounds { lowest, base }
    }

    /// Where the kernel stops the growth of the stack of the main thread.
    fn lowest_of_main(base: usize) -> usize {
        let mut limit = Limit { current: u64::MAX, maximum: u64::MAX };
        // SAFETY: a place for the C type.
        let known = unsafe { getrlimit(RLIMIT_STACK, &raw mut limit) } == 0 && limit.current != u64::MAX;
        let size = if known { usize::try_from(limit.current).unwrap_or(UNLIMITED) } else { UNLIMITED };
        // SAFETY: a function without conditions.
        let name = unsafe { getauxval(AT_EXECFN) };
        let name = std::ptr::with_exposed_provenance::<c_char>(usize::try_from(name).unwrap_or_default());
        // The limit counts from the end of the arguments and the environment, which are above the base: the name of the
        // program is the last text, and a null word follows it.
        let top = if name.is_null() {
            base
        } else {
            // SAFETY: a C string that the kernel leaves on the stack for the life of the process.
            name.addr() + unsafe { CStr::from_ptr(name) }.to_bytes_with_nul().len() + size_of::<usize>()
        };
        top.max(base).saturating_sub(size)
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::ffi::c_void;

    use super::Bounds;

    unsafe extern "C" {
        fn pthread_self() -> *mut c_void;
        fn pthread_get_stackaddr_np(thread: *mut c_void) -> *mut c_void;
        fn pthread_get_stacksize_np(thread: *mut c_void) -> usize;
    }

    pub(super) fn bounds() -> Bounds {
        // SAFETY: three functions without conditions, on the current thread.
        let (base, size) =
            unsafe { (pthread_get_stackaddr_np(pthread_self()), pthread_get_stacksize_np(pthread_self())) };
        Bounds { lowest: base.addr() - size, base: base.cast_const().cast() }
    }
}

/// Makes the stack of the current thread the one the heap of the core reads and the recursions look at.
pub fn use_thread_stack() {
    let Bounds { lowest, base } = system::bounds();
    LOWEST.set(lowest);
    // SAFETY: the code runs on the stack of its thread, which ends at that address.
    unsafe { Heap::set_stack(base) };
}

/// Changes the lowest address of the stack in use, and gives the one before.
pub(crate) fn replace_lowest(lowest: usize) -> usize {
    LOWEST.replace(lowest)
}

/// Whether the stack has room for another call of a recursion. It has when nobody said where the stack is.
pub(crate) fn has_room() -> bool {
    let here = 0_u8;
    (&raw const here).cast::<c_void>().addr() >= LOWEST.get() + RESERVE
}

/// Writes that the stack overflowed, with the last call of compiled code, when that is why the access to `address`
/// failed. `ip` is the address of the instruction and `frame` the frame pointer. It is for a signal handler: it takes
/// neither memory nor a lock.
pub fn explain_fault(address: usize, ip: usize, frame: usize, write: &mut dyn FnMut(&str)) {
    let lowest = LOWEST.get();
    if lowest == 0 || !(lowest.saturating_sub(REACH)..lowest + RESERVE).contains(&address) {
        return;
    }
    write("rt: core ");
    backtrace::write_number(core_ctx::with(core_ctx::CoreContext::core_id), write);
    write(": the stack overflowed");
    if symbolize::is_compiled(ip) {
        backtrace::note(ip, write);
    } else if frame > address {
        // SAFETY: the stack is in use from the access that failed up.
        unsafe {
            trace::walk(frame, |caller| {
                let compiled = symbolize::is_compiled(caller);
                if compiled {
                    // The address is the one after the call.
                    backtrace::note(caller - 1, write);
                }
                !compiled
            });
        }
    }
    write("\n");
}

#[cfg(test)]
mod tests {
    use super::{LOWEST, REACH, RESERVE, explain_fault, has_room, use_thread_stack};

    fn said(address: usize) -> String {
        let mut out = String::new();
        explain_fault(address, 0, 0, &mut |text| out.push_str(text));
        out
    }

    #[test]
    fn only_a_fault_at_the_end_of_the_stack_is_an_overflow() {
        assert_eq!(said(4096), "", "nobody said where the stack is");
        assert!(has_room());
        use_thread_stack();
        let lowest = LOWEST.get();
        assert!(has_room());
        for (address, expected) in [
            (lowest - 1, "rt: core 0: the stack overflowed\n"),
            (lowest - REACH, "rt: core 0: the stack overflowed\n"),
            (lowest - REACH - 1, ""),
            (lowest + RESERVE, ""),
            (8, ""),
        ] {
            assert_eq!(said(address), expected);
        }
        let here = (&raw const lowest).addr();
        LOWEST.set(here);
        assert!(!has_room());
    }
}
