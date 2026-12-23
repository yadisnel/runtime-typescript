//! Throwing (005 FR-005): the exception that carries an error through the frames, on the unwinder of the platform (the
//! toolchain's `libunwind.a` on musl, D-048), and the personality routine of compiled functions.
//!
//! Release builds of the runtime abort on a panic, and there a Rust frame ends the process when an exception crosses it.
//! So the entry points that throw are not Rust frames: [`throwing!`] writes each one in assembly around a Rust function
//! that has returned before the unwinding starts.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;

use rt_gc::{Heap, Roots};

#[cfg(not(miri))]
use crate::fail::end_uncaught;
use crate::lsda::{Landing, landing};

/// The class of rt's exceptions in the Itanium ABI: vendor `ATBI`, language `RTTS`.
const CLASS: u64 = u64::from_be_bytes(*b"ATBIRTTS");

/// `_Unwind_Exception` and the error it carries. The unwinder's part is 32 bytes; the rest is room for one that keeps
/// more.
#[repr(C, align(16))]
struct Exception {
    class: u64,
    cleanup: Option<extern "C" fn(i32, *mut Self)>,
    private: [u64; 6],
    error: *mut u8,
}

thread_local! {
    /// The exceptions on their way to a `catch`, whose errors are roots of the heap.
    static IN_FLIGHT: RefCell<Vec<NonNull<Exception>>> = const { RefCell::new(Vec::new()) };
    /// The one that the entry point running now throws when its Rust part returns.
    static PENDING: Cell<*mut Exception> = const { Cell::new(std::ptr::null_mut()) };
}

unsafe extern "C-unwind" {
    pub(crate) fn _Unwind_RaiseException(exception: *mut c_void) -> i32;
}

unsafe extern "C" {
    fn _Unwind_GetLanguageSpecificData(context: *mut c_void) -> *const u8;
    fn _Unwind_GetRegionStart(context: *mut c_void) -> usize;
    fn _Unwind_GetIP(context: *mut c_void) -> usize;
    fn _Unwind_SetIP(context: *mut c_void, ip: usize);
    fn _Unwind_SetGR(context: *mut c_void, register: i32, value: usize);
}

/// Reports the errors in flight to the collector.
fn roots(roots: &mut Roots<'_>) {
    IN_FLIGHT.with_borrow(|exceptions| {
        for exception in exceptions {
            // SAFETY: an exception is in the list from `throw` until `forget`, and its error is live in the meantime.
            unsafe { roots.value((*exception.as_ptr()).error) };
        }
    });
}

/// Makes the errors in flight roots of the heap of the current core.
pub(crate) fn start() {
    Heap::add_root_source(roots);
}

/// Takes an exception out of the list and frees it; gives its error.
fn forget(exception: NonNull<Exception>) -> *mut u8 {
    IN_FLIGHT.with_borrow_mut(|list| list.retain(|other| *other != exception));
    // SAFETY: the box of `throw`; it was in the list, and nothing else frees it.
    unsafe { Box::from_raw(exception.as_ptr()) }.error
}

extern "C" fn cleanup(_reason: i32, exception: *mut Exception) {
    if let Some(exception) = NonNull::new(exception) {
        forget(exception);
    }
}

/// Makes `error` the one the current entry point throws when its Rust part returns null.
pub(crate) fn throw(error: *mut u8) {
    let exception = Exception { class: CLASS, cleanup: Some(cleanup), private: [0; 6], error };
    let exception = NonNull::from(Box::leak(Box::new(exception)));
    IN_FLIGHT.with_borrow_mut(|list| list.push(exception));
    PENDING.set(exception.as_ptr());
}

/// The exception to throw now.
pub(crate) extern "C" fn take_pending() -> *mut c_void {
    PENDING.take().cast()
}

/// The error of an exception that a landing pad got, which leaves flight.
///
/// # Safety
///
/// `exception` is the first value of a landing pad that `rt_personality` chose as a `catch`, passed once.
pub(crate) unsafe fn catch(exception: *mut u8) -> *mut u8 {
    NonNull::new(exception.cast::<c_void>().cast()).map_or(std::ptr::null_mut(), forget)
}

/// Ends the process: no frame above catches the exception.
#[cfg(not(miri))]
pub(crate) extern "C" fn uncaught(_reason: i32) -> ! {
    let error = IN_FLIGHT.with_borrow(|list| {
        // SAFETY: the exceptions of the list are alive.
        list.last().and_then(|exception| NonNull::new(unsafe { exception.as_ref() }.error))
    });
    let message = error.map_or_else(
        || "an unknown error".to_owned(),
        |error| {
            // SAFETY: the list keeps the error of an exception in flight.
            unsafe { crate::backtrace::stack(error) }
        },
    );
    end_uncaught(&message)
}

const SEARCH_PHASE: i32 = 1;
const VERSION: i32 = 1;
/// The results of a personality routine.
const FATAL_PHASE_1: i32 = 3;
const HANDLER_FOUND: i32 = 6;
const INSTALL_CONTEXT: i32 = 7;
const CONTINUE_UNWIND: i32 = 8;

/// What to do with an exception in a frame of compiled code: go on, stop at its `catch`, or run its `finally`. Only
/// rt's own exceptions enter a `catch`: a panic of native code is no `Error`.
///
/// # Safety
///
/// The unwinder calls it with its own context of a frame whose language-specific data is as [`landing`] reads it.
pub(crate) unsafe fn personality(version: i32, actions: i32, class: u64, exception: *mut u8, context: *mut u8) -> i32 {
    if version != VERSION {
        return FATAL_PHASE_1;
    }
    let context = context.cast::<c_void>();
    // SAFETY: the caller's contract. The address is the return address of a call, so the call is one byte before it.
    let found = unsafe {
        let start = _Unwind_GetRegionStart(context);
        landing(_Unwind_GetLanguageSpecificData(context), start, _Unwind_GetIP(context) - 1)
    };
    let (pad, selector) = match found {
        Landing::Catch(pad) if class == CLASS => (pad, 1),
        Landing::Cleanup(pad) => (pad, 0),
        Landing::Catch(_) | Landing::None => return CONTINUE_UNWIND,
    };
    if actions & SEARCH_PHASE != 0 {
        return if selector == 1 { HANDLER_FOUND } else { CONTINUE_UNWIND };
    }
    // SAFETY: the caller's contract; the registers 0 and 1 are the ones a landing pad reads on both targets.
    unsafe {
        _Unwind_SetGR(context, 0, exception.expose_provenance());
        _Unwind_SetGR(context, 1, selector);
        _Unwind_SetIP(context, pad);
    }
    INSTALL_CONTEXT
}

/// A result of two registers.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    /// The one of the first register.
    pub first: u64,
    /// The one of the second.
    pub second: u64,
}

/// What a function gives when it has left an exception to be thrown: a second word that no result has.
pub(crate) const FAILED: Words = Words { first: 0, second: u64::MAX };

/// Whether a result of 64 bits is 0.
#[cfg(miri)]
pub(crate) fn is_zero<T>(result: &T) -> bool {
    // SAFETY: the functions of `throwing!` that are not a `pair fn` give 64 bits.
    unsafe { std::mem::transmute_copy::<T, u64>(result) == 0 }
}

/// Whether two words say that there is an exception.
#[cfg(miri)]
pub(crate) fn is_failed(result: &Words) -> bool {
    result.second == FAILED.second
}

/// An entry point that may throw: `name`, with the signature of the contract, calls the Rust function `inner` with its
/// arguments and returns its result, unless it is 0: then it throws the exception that `inner` left with [`throw`]. The
/// `inner` of a `pair fn` gives [`Words`], and says that it throws with [`FAILED`].
macro_rules! throwing {
    ($(#[$doc:meta])* fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty = $inner:path;) => {
        $crate::unwind::throwing! {
            @write "cbz x0, 2f", "test rax, rax\njz 2f", $crate::unwind::is_zero;
            $(#[$doc])* fn $name($($arg: $ty),*) -> $ret = $inner;
        }
    };
    ($(#[$doc:meta])* pair fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty = $inner:path;) => {
        $crate::unwind::throwing! {
            @write "cmn x1, #1\nb.eq 2f", "cmp rdx, -1\nje 2f", $crate::unwind::is_failed;
            $(#[$doc])* fn $name($($arg: $ty),*) -> $ret = $inner;
        }
    };
    (@write $arm:literal, $x86:literal, $fails:path;
     $(#[$doc:meta])* fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty = $inner:path;) => {
        $(#[$doc])*
        ///
        /// # Safety
        ///
        /// See the module.
        #[cfg(not(miri))]
        #[unsafe(no_mangle)]
        #[unsafe(naked)]
        pub unsafe extern "C-unwind" fn $name($($arg: $ty),*) -> $ret {
            #[cfg(target_arch = "aarch64")]
            std::arch::naked_asm!(
                ".cfi_startproc",
                "stp x29, x30, [sp, #-16]!",
                ".cfi_def_cfa_offset 16\n.cfi_offset w30, -8\n.cfi_offset w29, -16",
                "mov x29, sp",
                ".cfi_def_cfa w29, 16",
                "bl {inner}",
                $arm,
                "ldp x29, x30, [sp], #16",
                "ret",
                "2:",
                "bl {pending}",
                "bl {raise}",
                "bl {uncaught}",
                ".cfi_endproc",
                inner = sym $inner,
                pending = sym $crate::unwind::take_pending,
                raise = sym $crate::unwind::_Unwind_RaiseException,
                uncaught = sym $crate::unwind::uncaught,
            );
            #[cfg(target_arch = "x86_64")]
            std::arch::naked_asm!(
                ".cfi_startproc",
                "push rbp",
                ".cfi_def_cfa_offset 16\n.cfi_offset rbp, -16",
                "mov rbp, rsp",
                ".cfi_def_cfa_register rbp",
                "call {inner}",
                $x86,
                "pop rbp",
                ".cfi_remember_state\n.cfi_def_cfa rsp, 8",
                "ret",
                ".cfi_restore_state",
                "2:",
                "call {pending}",
                "mov rdi, rax",
                "call {raise}",
                "mov edi, eax",
                "call {uncaught}",
                ".cfi_endproc",
                inner = sym $inner,
                pending = sym $crate::unwind::take_pending,
                raise = sym $crate::unwind::_Unwind_RaiseException,
                uncaught = sym $crate::unwind::uncaught,
            );
        }

        /// The same function under Miri, which runs no assembly: the exception travels as a panic.
        ///
        /// # Safety
        ///
        /// See the module.
        #[cfg(miri)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C-unwind" fn $name($($arg: $ty),*) -> $ret {
            // SAFETY: the caller's contract. `$ret` is the type of the result, that of its first word or one with no value.
            unsafe {
                let result = $inner($($arg),*);
                if $fails(&result) {
                    std::panic::resume_unwind(Box::new($crate::unwind::take_pending().expose_provenance()));
                }
                std::mem::transmute_copy(&result)
            }
        }
    };
}
pub(crate) use throwing;
