//! The text of the stack of an error (`contracts/stack-format.md`), and of the calls under way for the
//! messages of the runtime.

use std::fmt::Write as _;
use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::Region;
use rt_gc::{Heap, object::header, object::kind};

use crate::error::{ErrorObject, is_error, text};
use crate::string_object::{self, MakeError, bytes};
use crate::symbolize::{Location, locate, locate_in_signal};
use crate::trace;

/// The causes a stack shows, one under the other.
const MAX_CAUSES: usize = 8;
const CAUSED_BY: &str = "\nCaused by: ";
/// The file with the classes of the errors, whose constructors are not part of a stack.
const ERROR_CLASSES: &str = "rt:errors.ts";

/// The lines of the first `limit` frames of the calls that return to `addresses`, each one after the end of the line
/// before. The constructors of the error classes, which are not shown, do not count.
fn frames(addresses: &[usize], limit: usize, full: bool) -> String {
    let mut out = String::new();
    let mut native = false;
    let mut first = true;
    let mut left = limit;
    for address in addresses {
        if left == 0 {
            break;
        }
        let (address, waits) = trace::place(*address);
        // The address is the one after the call.
        let places = locate(address.wrapping_sub(1));
        let is_native = places.is_none();
        if full && is_native && !native {
            out.push_str("\n    at <native>");
        }
        native = is_native;
        left -= usize::from(is_native);
        let counts = |place: &Location<'_>| full || place.file != ERROR_CLASSES;
        for place in places.into_iter().flatten() {
            if counts(&place) {
                if left == 0 {
                    break;
                }
                left -= 1;
            }
            let Location { function, hidden, file, line, column } = place;
            let shown = !hidden && file != ERROR_CLASSES;
            if full || shown && (first || !place.is_standard()) {
                let waits = if waits { "async " } else { "" };
                let _ = write!(out, "\n    at {waits}{function} ({file}:{line}:{column})");
            }
            first &= !shown;
        }
    }
    out
}

/// The calls of compiled code under way, one per line, each one after the end of the line before.
#[must_use]
pub fn here() -> String {
    frames(&trace::calls(trace::DEFAULT_LIMIT), trace::DEFAULT_LIMIT, trace::is_full())
}

/// Writes ` (GET src/app.ts:21:8)` for an address of compiled code and nothing for any other. A signal handler may call
/// it.
pub fn note(address: usize, write: &mut dyn FnMut(&str)) {
    let Some(place) = locate_in_signal(address).and_then(|mut frames| frames.next()) else { return };
    for piece in [" (", place.function, " ", place.file, ":"] {
        write(piece);
    }
    write_number(place.line, write);
    write(":");
    write_number(place.column, write);
    write(")");
}

/// Writes a number without memory of its own.
pub(crate) fn write_number(number: u32, write: &mut dyn FnMut(&str)) {
    let mut digits = [0; 10];
    let mut start = digits.len();
    let mut rest = number;
    loop {
        start -= 1;
        digits[start] = b'0' + (rest % 10).to_le_bytes()[0];
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    write(std::str::from_utf8(&digits[start..]).unwrap_or_default());
}

/// The text of the stack of an error with the errors that caused it: the one it keeps, or a new one. A cause that is
/// no error is not in it, as in Node.
///
/// # Safety
///
/// `error` is a live error.
#[must_use]
pub unsafe fn stack(error: NonNull<u8>) -> String {
    let mut out = String::new();
    let mut next = Some(error);
    for level in 0..=MAX_CAUSES {
        let Some(error) = next else { break };
        if level > 0 {
            out.push_str(CAUSED_BY);
        }
        // SAFETY: the caller's contract, and an object that is the cause of a live error is live.
        unsafe {
            let fields = error.cast::<ErrorObject>().as_ref();
            if let Some(kept) = kept(fields) {
                // It has its causes already.
                let blocks: Vec<&str> = kept.split(CAUSED_BY).take(MAX_CAUSES + 1 - level).collect();
                out.push_str(&blocks.join(CAUSED_BY));
                break;
            }
            out.push_str(&text(error));
            let (addresses, limit) = trace::addresses(fields.trace).unwrap_or_default();
            out.push_str(&frames(addresses, limit, trace::is_full()));
            next = fields.cause.get().as_object().filter(|cause| is_error(*cause));
        }
    }
    out
}

/// The text that an error keeps in place of its trace.
///
/// # Safety
///
/// `error` is a live error.
unsafe fn kept(error: &ErrorObject) -> Option<&str> {
    let kept = NonNull::new(error.trace)?;
    // SAFETY: the caller's contract; the field has a trace or a string.
    unsafe {
        if header(kept).type_id() != kind::STRING {
            return None;
        }
        std::str::from_utf8(bytes(kept)).ok()
    }
}

/// The string of `error.stack`, which the error keeps from the first time on.
///
/// # Errors
///
/// When the string does not fit in memory.
///
/// # Safety
///
/// `error` is a live error.
pub(crate) unsafe fn stack_string(error: NonNull<u8>) -> Result<NonNull<u8>, MakeError> {
    // SAFETY: the caller's contract. The handle keeps the error while the string is made.
    unsafe {
        let fields = error.cast::<ErrorObject>().as_ptr();
        if kept(&*fields).is_some()
            && let Some(kept) = NonNull::new((*fields).trace)
        {
            return Ok(kept);
        }
        let _handle = Heap::root(error);
        let string = string_object::from_utf8(stack(error).as_bytes(), Region::Heap)?;
        // The error of a core without memory is a constant.
        if header(error).region() != Region::ReadOnly {
            let _ = write_barrier(error, (&raw const (*fields).trace).cast(), string.as_ptr());
            (*fields).trace = string.as_ptr();
        }
        Ok(string)
    }
}
