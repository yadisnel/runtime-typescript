//! The failures of compiled code and of the runtime under it: the errors they throw (003, 004, 005) and what ends the
//! process, which the runtime decides.

use std::ptr::NonNull;
use std::sync::OnceLock;

use rt_gc::generations::ArenaStore;
use rt_gc::{Heap, OutOfMemory, core_ctx};

use crate::error::{ErrorClass, new_error, out_of_memory};
use crate::string::{ERR_STRING_TOO_LONG, StringError};
use crate::string_object::MakeError;
use crate::trace;

/// The exit code of a process whose core has no memory (011 FR-012): that of one the kernel kills for its memory.
pub const EXIT_OUT_OF_MEMORY: i32 = 137;
/// The exit code of an uncaught error (005 FR-014).
pub const EXIT_UNCAUGHT: i32 = 1;
/// The exit code of a process that stops on a defect of the compiler: that of `abort`.
pub const EXIT_ABORT: i32 = 134;

/// Writes a line to the log and ends the process with a code.
type End = fn(&str, i32) -> !;

static END: OnceLock<End> = OnceLock::new();

/// Sets how the process ends, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_end(end: End) {
    assert!(END.set(end).is_ok(), "the end of the process is set twice");
}

/// Ends the process. Without a runtime that knows how, it panics: the entry points do not unwind, so that ends it too.
pub(crate) fn end(message: &str, code: i32) -> ! {
    match END.get() {
        Some(end) => end(message, code),
        None => panic!("{message}"),
    }
}

/// Ends the process because nothing handles an error whose stack is `text` (005 FR-014).
pub fn end_uncaught(text: &str) -> ! {
    end(&format!("rt: uncaught error: {text}"), EXIT_UNCAUGHT)
}

/// A new error of the runtime with its trace, or the one of a core without memory.
pub(crate) fn error(class: ErrorClass, code: &str, message: &str) -> NonNull<u8> {
    let Ok(error) = new_error(class, code, message) else { return out_of_memory() };
    let _handle = Heap::root(error);
    // SAFETY: a new error of the heap, which the handle keeps.
    unsafe { trace::record(error) };
    error
}

/// The error of an allocation that failed. Outside a request nobody can go on without memory, and the process ends.
#[must_use]
pub fn memory_error(failure: OutOfMemory) -> NonNull<u8> {
    if core_ctx::with(core_ctx::CoreContext::in_request) {
        return out_of_memory();
    }
    let core = core_ctx::with(core_ctx::CoreContext::core_id);
    end(&format!("rt: core {core}: {failure}"), EXIT_OUT_OF_MEMORY)
}

/// The error of a string that could not be made.
pub(crate) fn string_error(failure: MakeError) -> NonNull<u8> {
    let failure = match failure {
        MakeError::Memory(failure) => return memory_error(failure),
        MakeError::Text(failure) => failure,
    };
    match failure {
        StringError::TooLong { .. } => {
            error(ErrorClass::Range, ERR_STRING_TOO_LONG, "A string has at most 4294967295 bytes")
        }
        StringError::InvalidUtf8 { valid_up_to } => {
            error(ErrorClass::Type, failure.code(), &format!("The bytes are not UTF-8 from byte {valid_up_to} on"))
        }
    }
}

/// Stops the process on a store the escape analysis should have made impossible.
pub(crate) fn arena_store(store: ArenaStore) -> ! {
    end(&store.to_string(), EXIT_ABORT)
}
