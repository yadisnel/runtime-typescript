//! The functions compiled code calls (`contracts/api-rt-abi.md`), with the C calling convention. The ones that
//! may throw are written with [`throwing!`]: a Rust function does the work and returns 0 when it left an exception.
//!
//! # Safety
//!
//! Compiled code upholds the contract of every function here: pointers are live objects of the type the contract names,
//! on the core that runs, which `start_core` prepared.

use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::{Flags, Region};
use rt_gc::object::kind;

use crate::alloc::{self, allocate, region};
use crate::bigint_entry::bigint_entry_points;
pub use crate::bigint_entry::{
    rt_bigint_binary, rt_bigint_compare, rt_bigint_compare_number, rt_bigint_compare_string, rt_bigint_from_number,
    rt_bigint_from_string, rt_bigint_low, rt_bigint_to_number, rt_bigint_to_string, rt_bigint_unary,
};
use crate::bytes_entry::bytes_entry_points;
use crate::calls::call_entry_points;
pub use crate::calls::{
    rt_call_bytes, rt_call_cancel, rt_call_end, rt_call_failed, rt_call_new, rt_call_now, rt_call_number,
    rt_call_put_bytes, rt_call_put_number, rt_call_put_text, rt_call_start, rt_call_text, rt_call_texts,
};
use crate::clone_entry::clone_entry_points;
use crate::compression_entry::compression_entry_points;
use crate::comptime_entry::comptime_entry_points;
use crate::console_entry::console_entry_points;
use crate::constant_entry::constant_entry_points;
use crate::context_entry::context_entry_points;
use crate::crypto_entry::crypto_entry_points;
use crate::date_entry::date_entry_points;
use crate::decimal_entry::decimal_entry_points;
use crate::encoded_entry::encoded_entry_points;
use crate::encoding_entry::encoding_entry_points;
use crate::error::ErrorClass;
use crate::fail::{arena_store, error, memory_error, string_error};
use crate::hash_entry::hash_entry_points;
use crate::intl_entry::intl_entry_points;
use crate::json_entry::json_entry_points;
use crate::lifecycle::lifecycle_entry_points;
use crate::log_entry::log_entry_points;
use crate::math_entry::math_entry_points;
use crate::number_entry::number_entry_points;
use crate::process_entry::process_entry_points;
pub use crate::process_entry::{
    rt_process_arguments, rt_process_exit, rt_process_folder, rt_process_variables, rt_reload_count, rt_reload_wait,
    rt_settings_read, rt_settings_tell, rt_terminal_columns, rt_terminal_is, rt_terminal_line, rt_terminal_wait,
    rt_terminal_write,
};
use crate::promise;
use crate::regex_entry::regex_entry_points;
pub use crate::regex_entry::{
    rt_group_place, rt_match_list, rt_match_record, rt_regex_escape, rt_regex_known, rt_regex_matches, rt_regex_names,
    rt_regex_replace, rt_regex_source, rt_regex_split, rt_regex_test,
};
use crate::request_entry::request_entry_points;
pub use crate::request_entry::{
    rt_request_answer, rt_request_fail, rt_request_has_body, rt_request_headers, rt_request_part, rt_request_taken,
};
use crate::shared_bytes::shared_bytes_entry_points;
use crate::smp_entry::smp_entry_points;
use crate::string_entry::string_entry_points;
pub use crate::string_entry::{
    rt_integer_to_string, rt_string_buffer_append, rt_string_buffer_finish, rt_string_buffer_new, rt_string_build,
    rt_string_built, rt_string_char_at, rt_string_char_code_at, rt_string_code_point_at, rt_string_ends_with,
    rt_string_equals, rt_string_from_code_point, rt_string_index_of, rt_string_is_well_formed, rt_string_join,
    rt_string_last_index_of, rt_string_length, rt_string_next, rt_string_pad, rt_string_repeat, rt_string_replace,
    rt_string_slice, rt_string_split, rt_string_starts_with, rt_string_substring, rt_string_symbol,
    rt_string_to_lower_case, rt_string_to_upper_case, rt_string_to_well_formed, rt_string_trim, rt_unsigned_to_string,
};
use crate::string_methods;
use crate::string_object::{self, bytes};
use crate::symbol::symbol_entry_points;
use crate::test_entry::test_entry_points;
pub use crate::test_entry::{
    rt_test_clock_pending, rt_test_clock_start, rt_test_clock_step, rt_test_clock_stop, rt_test_cover, rt_test_covered,
    rt_test_seed, rt_test_time, rt_test_timers, rt_test_wait,
};
use crate::text_entry::text_entry_points;
pub use crate::text_entry::{
    rt_text_class, rt_text_fold, rt_text_graphemes, rt_text_has_format, rt_text_is_word, rt_text_segments,
    rt_text_title, rt_text_unescape, rt_text_width,
};
use crate::time_entry::time_entry_points;
use crate::unicode_entry::unicode_entry_points;
pub use crate::unicode_entry::{rt_locale_checked, rt_string_normalize, rt_string_to_locale_case};
use crate::unwind::{self, throw, throwing};
use crate::uri_entry::uri_entry_points;
use crate::url_entry::url_entry_points;
pub use crate::url_entry::{
    rt_form_pairs, rt_form_parts, rt_form_text, rt_url_origin, rt_url_parse, rt_url_pattern, rt_url_pattern_input,
    rt_url_places, rt_url_set,
};
use crate::value_entry::value_entry_points;
use crate::weak_entry::weak_entry_points;
use crate::{backtrace, debugger, microtasks, num_format, num_parse, preempt, stack, trace};

/// What a function that cannot give an object returns when all went well: it only has to differ from 0.
pub(crate) const DONE: usize = 1;

/// Leaves `error` to be thrown.
pub(crate) fn thrown(error: NonNull<u8>) -> *mut u8 {
    throw(error.as_ptr());
    std::ptr::null_mut()
}

/// The object made, or null with its error left to be thrown.
pub(crate) fn or_throw<E>(made: Result<NonNull<u8>, E>, error: impl FnOnce(E) -> NonNull<u8>) -> *mut u8 {
    made.map_or_else(|failure| thrown(error(failure)), NonNull::as_ptr)
}

/// An object compiled code passed.
pub(crate) fn object(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("rt: compiled code passed null where an object goes")
}

extern "C" fn alloc_heap(type_id: u32, size: u32) -> *mut u8 {
    or_throw(allocate(type_id, size as usize, Region::Heap), memory_error)
}

extern "C" fn alloc_arena(type_id: u32, size: u32) -> *mut u8 {
    or_throw(allocate(type_id, size as usize, Region::Arena), memory_error)
}

extern "C" fn alloc_beside(type_id: u32, size: u32, held: *mut u8) -> *mut u8 {
    or_throw(allocate(type_id, size as usize, alloc::region_to_hold(held)), memory_error)
}

extern "C" fn alloc_array(type_id: u32, elem_type: u32, elem_size: u32, capacity: i64, to: u8) -> *mut u8 {
    or_throw(alloc::new_array(type_id, (elem_type, elem_size), capacity, region(to)), memory_error)
}

unsafe extern "C" fn array_grow(array: *mut u8, elem_type: u32, elem_size: u32, min_capacity: i64) -> usize {
    // SAFETY: the contract of `rt_array_grow`.
    match unsafe { alloc::grow(object(array), (elem_type, elem_size), min_capacity) } {
        Ok(()) => DONE,
        Err(failure) => thrown(memory_error(failure)).addr(),
    }
}

unsafe extern "C" fn array_kept(array: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_array_kept`.
    or_throw(unsafe { alloc::kept(object(array)) }, memory_error)
}

throwing! {
    /// Allocates in the core's heap.
    fn rt_alloc_heap(type_id: u32, size: u32) -> *mut u8 = alloc_heap;
}
throwing! {
    /// Allocates in the current arena, or in the heap when there is none.
    fn rt_alloc_arena(type_id: u32, size: u32) -> *mut u8 = alloc_arena;
}
throwing! {
    /// Allocates in the current arena when `held`, which the object will hold, is in an arena; and else in the heap.
    fn rt_alloc_beside(type_id: u32, size: u32, held: *mut u8) -> *mut u8 = alloc_beside;
}
throwing! {
    /// Allocates an array of a type and its buffer.
    fn rt_alloc_array(type_id: u32, elem_type: u32, elem_size: u32, capacity: i64, region: u8) -> *mut u8 = alloc_array;
}
throwing! {
    /// Makes room in an array for `min_capacity` elements.
    fn rt_array_grow(array: *mut u8, elem_type: u32, elem_size: u32, min_capacity: i64) -> () = array_grow;
}
throwing! {
    /// Gives an array that is in no arena: the same one, or a copy in the heap.
    fn rt_array_kept(array: *mut u8) -> *mut u8 = array_kept;
}

/// Runs before a pointer is stored in a heap object; it does not store it.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_write_barrier(object: *mut u8, field: *mut *mut u8, value: *mut u8) {
    let Some(object) = NonNull::new(object) else { return };
    // SAFETY: the contract of this function.
    if let Err(store) = unsafe { write_barrier(object, field.cast_const().cast(), value) } {
        arena_store(store);
    }
}

unsafe extern "C" fn string_from_utf8(ptr: *const u8, len: usize, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_from_utf8`; an empty text may come with any address.
    let text = if len == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(ptr, len) } };
    or_throw(string_object::from_utf8(text, region(to)), string_error)
}

unsafe extern "C" fn string_concat(a: *mut u8, b: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_concat`.
    or_throw(unsafe { string_object::concat(object(a), object(b), region(to)) }, string_error)
}

extern "C" fn number_to_string(value: f64, radix: u32, to: u8) -> *mut u8 {
    if radix == 10
        && let Some(text) = rt_jsnum::number::short(value)
    {
        return or_throw(string_methods::new_number(&text, region(to)), memory_error);
    }
    match num_format::to_radix(value, radix) {
        Ok(text) => or_throw(string_object::from_utf8(text.as_bytes(), region(to)), string_error),
        Err(failure) => thrown(error(ErrorClass::Range, "ERR_RADIX", &failure.0)),
    }
}

throwing! {
    /// A string with a copy of `len` bytes of UTF-8.
    fn rt_string_from_utf8(ptr: *const u8, len: usize, region: u8) -> *mut u8 = string_from_utf8;
}
throwing! {
    /// `a + b`.
    fn rt_string_concat(a: *mut u8, b: *mut u8, region: u8) -> *mut u8 = string_concat;
}
throwing! {
    /// `value.toString(radix)`.
    fn rt_number_to_string(value: f64, radix: u32, region: u8) -> *mut u8 = number_to_string;
}

/// The order of two strings: −1, 0 or 1.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_compare(a: *mut u8, b: *mut u8) -> i32 {
    // SAFETY: the contract of this function.
    unsafe { string_object::compare(object(a), object(b)) as i32 }
}

/// The byte offset of the UTF-16 unit at `index`, or −1 outside the string.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_utf16_index(s: *mut u8, index: i64) -> i64 {
    // SAFETY: the contract of this function.
    unsafe { string_object::byte_offset(object(s), index) }.map_or(-1, i64::from)
}

/// `Number(s)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_to_number(s: *mut u8) -> f64 {
    // SAFETY: the contract of this function. A lone surrogate is no part of a number, so a string with one is none.
    std::str::from_utf8(unsafe { bytes(object(s)) }).map_or(f64::NAN, num_parse::to_number)
}

/// Whether the object `value` is an array or a tuple.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_value_is_array(value: *mut u8) -> u8 {
    // SAFETY: the contract of this function.
    let id = unsafe { rt_gc::object::header(object(value)) }.type_id();
    u8::from(rt_gc::TypeInfo::is_list(id))
}

/// Whether the object `value` is of a type of the program: no string, function or object that only the runtime makes.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_object_is_made(value: *mut u8) -> u8 {
    // SAFETY: the contract of this function.
    let id = unsafe { rt_gc::object::header(object(value)) }.type_id();
    u8::from(id >= kind::FIRST_PROGRAM)
}

/// Marks the object `value` as frozen, for `Object.isFrozen`. One in read-only memory already is.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_object_freeze(value: *mut u8) {
    let value = object(value);
    // SAFETY: the contract of this function; the header of an object outside read-only memory can be written.
    unsafe {
        let header = rt_gc::object::header(value);
        if header.region() != Region::ReadOnly {
            rt_gc::object::set_header(value, header.with(Flags::FROZEN));
        }
    }
}

/// Whether the object `value` was given to `rt_object_freeze` or is in read-only memory.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_object_is_frozen(value: *mut u8) -> u8 {
    // SAFETY: the contract of this function.
    let header = unsafe { rt_gc::object::header(object(value)) };
    u8::from(header.has(Flags::FROZEN) || header.region() == Region::ReadOnly)
}

/// Marks `array`, a copy that the program takes for the original, as one that no write may change. `Object.isFrozen` does not see it.
///
/// # Safety
///
/// `array` is a live array outside read-only memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_array_lock(array: *mut u8) {
    let array = object(array);
    // SAFETY: the contract of this function.
    unsafe { rt_gc::object::set_header(array, rt_gc::object::header(array).with(Flags::LOCKED)) };
}

unsafe extern "C" fn array_write(array: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_array_write_check`.
    if !unsafe { rt_gc::object::header(object(array)) }.has(Flags::LOCKED) {
        return array;
    }
    let message = "The array is a copy, so a write would not reach the original";
    thrown(error(ErrorClass::Type, "ERR_BAD_CAST", message))
}

extern "C" fn throw_error(error: *mut u8) -> *mut u8 {
    throw(error);
    std::ptr::null_mut()
}

/// The ids of the types say nothing to who reads the message, and the names are not in the program.
extern "C" fn checked_cast_fail(_expected_type: u32, actual_type: u32) -> *mut u8 {
    let message = if actual_type == kind::FREE {
        "The value is not an object of the class that is asked for"
    } else {
        "The value is an object of another class than the one that is asked for"
    };
    thrown(error(ErrorClass::Type, "ERR_BAD_CAST", message))
}

extern "C" fn null_assertion_fail() -> *mut u8 {
    thrown(error(ErrorClass::Type, "ERR_NULL_ASSERTION", "The value is null or undefined"))
}

extern "C" fn overflow_fail() -> *mut u8 {
    thrown(error(ErrorClass::Range, "ERR_INT_OVERFLOW", "The result does not fit in its integer type"))
}

/// Something that is not null while the stack has room for another call.
extern "C" fn stack_check() -> *mut u8 {
    if stack::has_room() {
        return NonNull::dangling().as_ptr();
    }
    thrown(error(ErrorClass::Range, "ERR_STACK_OVERFLOW", "Maximum call stack size exceeded"))
}

extern "C" fn div_zero_fail() -> *mut u8 {
    thrown(error(ErrorClass::Range, "ERR_DIV_ZERO", "Division by zero"))
}

extern "C" fn index_gap_fail(index: f64, length: i64) -> *mut u8 {
    let shown = num_format::to_string(index);
    let message = if index >= 0.0 && index.fract() == 0.0 {
        format!("The index {shown} is past the end of an array of length {length}")
    } else {
        format!("The index {shown} is not a whole number from 0 to {length}, the length of the array")
    };
    thrown(error(ErrorClass::Range, "ERR_INDEX_GAP", &message))
}

unsafe extern "C" fn tdz_fail(name: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_tdz_fail`.
    let name = String::from_utf8_lossy(unsafe { bytes(object(name)) });
    let message = format!("Cannot access '{name}' before initialization");
    thrown(error(ErrorClass::Reference, "ERR_TDZ", &message))
}

unsafe extern "C" fn cast_fail(expected: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_cast_fail`.
    let expected = String::from_utf8_lossy(unsafe { bytes(object(expected)) });
    thrown(error(ErrorClass::Type, "ERR_BAD_CAST", &format!("The value is not of the type '{expected}'")))
}

extern "C" fn group_fail(group: i64) -> *mut u8 {
    let message = if group < 0 {
        "A group of the match took no part: `m[i]` and `m.at(i)` give it as `undefined`".to_owned()
    } else {
        format!("The group {group} took no part in the match: `m[{group}]` and `m.at({group})` give it as `undefined`")
    };
    thrown(error(ErrorClass::Type, "ERR_BAD_CAST", &message))
}

unsafe extern "C" fn property_type_fail(name: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_property_type_fail`.
    let name = String::from_utf8_lossy(unsafe { bytes(object(name)) });
    let message = if name.is_empty() {
        "The properties of this object are not known".to_owned()
    } else {
        format!("The property '{name}' holds a value that its type does not admit")
    };
    thrown(error(ErrorClass::Type, "ERR_BAD_CAST", &message))
}

throwing! {
    /// Throws an error.
    fn rt_throw(error: *mut u8) -> ! = throw_error;
}
throwing! {
    /// Throws the `TypeError` of a checked cast.
    fn rt_checked_cast_fail(expected_type: u32, actual_type: u32) -> ! = checked_cast_fail;
}
throwing! {
    /// Throws the `TypeError` of `x!`.
    fn rt_null_assertion_fail() -> ! = null_assertion_fail;
}
throwing! {
    /// Throws the `RangeError` of an integer overflow.
    fn rt_overflow_fail() -> ! = overflow_fail;
}
throwing! {
    /// Throws the `RangeError` of a recursion when the stack has no room for another call.
    fn rt_stack_check() -> () = stack_check;
}
throwing! {
    /// Throws the `RangeError` of an integer division by zero.
    fn rt_div_zero_fail() -> ! = div_zero_fail;
}
throwing! {
    /// Throws the `RangeError` of a write past the end of an array, or at a number that is no index.
    fn rt_index_gap_fail(index: f64, length: i64) -> ! = index_gap_fail;
}
throwing! {
    /// Throws the `ReferenceError` of a binding read before its initialization; `name` is a string.
    fn rt_tdz_fail(name: *mut u8) -> ! = tdz_fail;
}
throwing! {
    /// Throws the `TypeError` of a cast to the type that `expected`, a string, writes.
    fn rt_cast_fail(expected: *mut u8) -> ! = cast_fail;
}
throwing! {
    /// Throws a `TypeError` with code `ERR_BAD_CAST` when `array` was given to `rt_array_lock` or is a
    /// copy of `rt_unknown_list`; else gives it.
    fn rt_array_write_check(array: *mut u8) -> *mut u8 = array_write;
}
throwing! {
    /// Throws the `TypeError` of the group `group` of a match, which took no part in it, where a text is asked for; a
    /// negative one when the code does not know which it is.
    fn rt_group_fail(group: i64) -> ! = group_fail;
}
throwing! {
    /// Throws the `TypeError` of a property whose value is not of its type, or of an object without a known one when
    /// `name`, a string, is empty.
    fn rt_property_type_fail(name: *mut u8) -> ! = property_type_fail;
}

/// The error of the exception a landing pad got.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_catch(exception: *mut u8) -> *mut u8 {
    // SAFETY: the contract of this function.
    unsafe { unwind::catch(exception) }
}

/// The personality routine of compiled functions.
///
/// # Safety
///
/// Only the unwinder calls it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_personality(
    version: i32,
    actions: i32,
    class: u64,
    exception: *mut u8,
    context: *mut u8,
) -> i32 {
    // SAFETY: the unwinder's contract.
    unsafe { unwind::personality(version, actions, class, exception, context) }
}

/// Records the stack of a new error.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_error_capture(error: *mut u8) {
    // SAFETY: the contract of this function.
    unsafe { trace::record(object(error)) };
}

unsafe extern "C" fn error_suppress(error: *mut u8, suppressed: *mut u8) -> *mut u8 {
    or_throw(crate::error::suppressed_error(object(error), object(suppressed)), memory_error)
}

throwing! {
    /// The `SuppressedError` of `error`, which a disposal threw, and of the error it takes the place of.
    fn rt_error_suppress(error: *mut u8, suppressed: *mut u8) -> *mut u8 = error_suppress;
}

unsafe extern "C" fn error_stack(error: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_error_stack`.
    or_throw(unsafe { backtrace::stack_string(object(error)) }, string_error)
}

throwing! {
    /// `error.stack`.
    fn rt_error_stack(error: *mut u8) -> *mut u8 = error_stack;
}

/// `Error.stackTraceLimit`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_error_stack_limit() -> i32 {
    i32::try_from(trace::limit()).unwrap_or(i32::MAX)
}

/// `Error.stackTraceLimit = limit`; a negative limit is 0.
#[unsafe(no_mangle)]
pub extern "C" fn rt_error_set_stack_limit(limit: i32) {
    trace::set_limit(usize::try_from(limit).unwrap_or_default());
}

/// Ends the process: the escape analysis let an arena pointer into the heap.
#[unsafe(no_mangle)]
pub extern "C" fn rt_arena_violation(object_type: u32, value_type: u32) -> ! {
    arena_store(rt_gc::generations::ArenaStore { object_type, value_type })
}

/// Whether a debugger traces the process.
#[unsafe(no_mangle)]
pub extern "C" fn rt_debugger_attached() -> bool {
    debugger::is_attached()
}

/// Gives the core to the reactor until the turn of the task comes again.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rt_preempt_yield() {
    preempt::yield_now();
}

extern "C" fn promise_new(type_id: u32, to: u8) -> *mut u8 {
    or_throw(promise::new_promise(type_id, region(to)), memory_error)
}

unsafe extern "C" fn await_promise(state: *mut u8, promise: *mut u8, resume: extern "C-unwind" fn(*mut u8)) -> usize {
    // This function returns to `rt_await`, which returns to the code that waits.
    let place = trace::outer(trace::frame_pointer!());
    // SAFETY: the contract of `rt_await`.
    match unsafe { promise::wait(state, object(promise), resume, place) } {
        Ok(()) => DONE,
        Err(failure) => thrown(memory_error(failure)).addr(),
    }
}

throwing! {
    /// A pending promise of a registered type.
    fn rt_promise_new(type_id: u32, region: u8) -> *mut u8 = promise_new;
}
throwing! {
    /// Resumes `state` in a microtask once `promise` is settled.
    fn rt_await(state: *mut u8, promise: *mut u8, resume: extern "C-unwind" fn(*mut u8)) -> () = await_promise;
}

/// Fulfills a promise with the value at `value`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_promise_resolve(promise: *mut u8, value: *const u8) {
    // SAFETY: the contract of this function.
    if let Err(store) = unsafe { promise::resolve(object(promise), value) } {
        arena_store(store);
    }
}

/// Rejects a promise with an error.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_promise_reject(promise: *mut u8, error: *mut u8) {
    // SAFETY: the contract of this function.
    if let Err(store) = unsafe { promise::reject(object(promise), error) } {
        arena_store(store);
    }
}

/// Makes a pending promise stand for an object with a `then`, with the list of what follows it.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_promise_adopt(promise: *mut u8, followers: *mut u8) {
    // SAFETY: the contract of this function.
    if let Err(store) = unsafe { promise::adopt(object(promise), followers) } {
        arena_store(store);
    }
}

/// The list of what follows a pending promise that stands for an object with a `then`; null for any other promise.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_promise_followers(promise: *mut u8) -> *mut u8 {
    // SAFETY: the contract of this function.
    unsafe { promise::followers(object(promise)) }
}

/// Queues a microtask.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_microtask_enqueue(f: extern "C-unwind" fn(*mut u8), env: *mut u8) {
    // SAFETY: the contract of this function.
    unsafe { microtasks::enqueue(f, env) };
}

/// An entry point by name, for whoever links compiled code without a linker.
pub type EntryPoint = (&'static str, *const ());

/// Pairs each function with its name.
macro_rules! named {
    ($($name:ident),*) => { [$((stringify!($name), $name as *const ())),*] };
}
pub(crate) use named;

/// The entry points that throw what a check of compiled code found.
fn failure_entry_points() -> [EntryPoint; 10] {
    named![
        rt_checked_cast_fail,
        rt_null_assertion_fail,
        rt_overflow_fail,
        rt_div_zero_fail,
        rt_index_gap_fail,
        rt_tdz_fail,
        rt_property_type_fail,
        rt_cast_fail,
        rt_group_fail,
        rt_arena_violation
    ]
}

/// Those of memory, texts, errors and promises.
fn core_entry_points() -> [EntryPoint; 37] {
    named![
        rt_alloc_heap,
        rt_alloc_arena,
        rt_alloc_beside,
        rt_alloc_array,
        rt_array_grow,
        rt_array_kept,
        rt_write_barrier,
        rt_string_from_utf8,
        rt_string_concat,
        rt_string_compare,
        rt_string_utf16_index,
        rt_number_to_string,
        rt_string_to_number,
        rt_value_is_array,
        rt_object_is_made,
        rt_object_freeze,
        rt_array_lock,
        rt_array_write_check,
        rt_object_is_frozen,
        rt_throw,
        rt_catch,
        rt_personality,
        rt_error_capture,
        rt_error_suppress,
        rt_error_stack,
        rt_error_stack_limit,
        rt_error_set_stack_limit,
        rt_debugger_attached,
        rt_preempt_yield,
        rt_promise_new,
        rt_promise_resolve,
        rt_promise_reject,
        rt_promise_adopt,
        rt_promise_followers,
        rt_await,
        rt_microtask_enqueue,
        rt_stack_check
    ]
}

/// Every entry point this crate defines. `rt_need_preempt` and `rt_preempt_monitor` are the engine's.
#[must_use]
pub fn entry_points() -> Vec<EntryPoint> {
    core_entry_points()
        .into_iter()
        .chain(failure_entry_points())
        .chain(bigint_entry_points())
        .chain(bytes_entry_points())
        .chain(crypto_entry_points())
        .chain(shared_bytes_entry_points())
        .chain(encoded_entry_points())
        .chain(string_entry_points())
        .chain(number_entry_points())
        .chain(math_entry_points())
        .chain(clone_entry_points())
        .chain(context_entry_points())
        .chain(log_entry_points())
        .chain(smp_entry_points())
        .chain(comptime_entry_points())
        .chain(console_entry_points())
        .chain(constant_entry_points())
        .chain(date_entry_points())
        .chain(time_entry_points())
        .chain(decimal_entry_points())
        .chain(intl_entry_points())
        .chain(json_entry_points())
        .chain(unicode_entry_points())
        .chain(text_entry_points())
        .chain(regex_entry_points())
        .chain(uri_entry_points())
        .chain(url_entry_points())
        .chain(encoding_entry_points())
        .chain(compression_entry_points())
        .chain(request_entry_points())
        .chain(call_entry_points())
        .chain(lifecycle_entry_points())
        .chain(process_entry_points())
        .chain(test_entry_points())
        .chain(hash_entry_points())
        .chain(value_entry_points())
        .chain(weak_entry_points())
        .chain(symbol_entry_points())
        .collect()
}
