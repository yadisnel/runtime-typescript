//! The functions compiled code calls (FR-011, `contracts/api-rt-abi.md`), with the C calling convention. The ones that
//! may throw are written with [`throwing!`]: a Rust function does the work and returns 0 when it left an exception.
//!
//! # Safety
//!
//! Compiled code upholds the contract of every function here: pointers are live objects of the type the contract names,
//! on the core that runs, which `start_core` prepared.

use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::{Flags, Region};

use crate::alloc::{self, allocate, region};
use crate::bigint::{self, BigIntError, BinaryOp, UnaryOp};
use crate::error::ErrorClass;
use crate::fail::{arena_store, error, memory_error, string_error};
use crate::math_entry::math_entry_points;
use crate::number_entry::number_entry_points;
use crate::promise::{self, PromiseError};
use crate::string_entry::string_entry_points;
pub use crate::string_entry::{
    rt_integer_to_string, rt_string_buffer_append, rt_string_buffer_finish, rt_string_buffer_new, rt_string_char_at,
    rt_string_char_code_at, rt_string_code_point_at, rt_string_ends_with, rt_string_equals, rt_string_from_code_point,
    rt_string_index_of, rt_string_is_well_formed, rt_string_join, rt_string_last_index_of, rt_string_length,
    rt_string_next, rt_string_pad, rt_string_repeat, rt_string_replace, rt_string_slice, rt_string_split,
    rt_string_starts_with, rt_string_substring, rt_string_symbol, rt_string_to_lower_case, rt_string_to_upper_case,
    rt_string_to_well_formed, rt_string_trim, rt_unsigned_to_string,
};
use crate::string_object::{self, bytes};
use crate::unwind::{self, throw, throwing};
use crate::uri_entry::uri_entry_points;
use crate::{backtrace, microtasks, num_format, num_parse, preempt, stack, trace};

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

extern "C" fn alloc_array(elem_type: u32, elem_size: u32, capacity: i64, to: u8) -> *mut u8 {
    or_throw(alloc::new_array((elem_type, elem_size), capacity, region(to)), memory_error)
}

unsafe extern "C" fn array_grow(array: *mut u8, elem_type: u32, elem_size: u32, min_capacity: i64) -> usize {
    // SAFETY: the contract of `rt_array_grow`.
    match unsafe { alloc::grow(object(array), (elem_type, elem_size), min_capacity) } {
        Ok(()) => DONE,
        Err(failure) => thrown(memory_error(failure)).addr(),
    }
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
    /// Allocates an array and its buffer.
    fn rt_alloc_array(elem_type: u32, elem_size: u32, capacity: i64, region: u8) -> *mut u8 = alloc_array;
}
throwing! {
    /// Makes room in an array for `min_capacity` elements.
    fn rt_array_grow(array: *mut u8, elem_type: u32, elem_size: u32, min_capacity: i64) -> () = array_grow;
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

/// The error of a `bigint` operation.
fn bigint_error(failure: BigIntError, size: usize) -> NonNull<u8> {
    if failure == BigIntError::OutOfMemory {
        return memory_error(rt_gc::OutOfMemory { size });
    }
    let class = if failure == BigIntError::NotDigits { ErrorClass::Syntax } else { ErrorClass::Range };
    error(class, failure.code(), &failure.to_string())
}

/// Runs an operation with memory of the region `to`; the result, or 0 with its error left to be thrown.
fn bigint_result(
    to: u8,
    run: impl FnOnce(&mut dyn FnMut(usize) -> Option<NonNull<u8>>) -> Result<u64, BigIntError>,
) -> u64 {
    let mut asked = 0;
    let result = run(&mut |size| {
        asked = size;
        allocate(rt_gc::object::kind::BIGINT, size, region(to)).ok()
    });
    result.unwrap_or_else(|failure| {
        thrown(bigint_error(failure, asked));
        0
    })
}

unsafe extern "C" fn bigint_binary(op: u32, a: u64, b: u64, to: u8) -> u64 {
    let op = BinaryOp::ALL[op as usize];
    // SAFETY: the contract of `rt_bigint_binary`; the operands are read before the result is allocated.
    bigint_result(to, |alloc| unsafe { bigint::binary(op, a, b, alloc) })
}

unsafe extern "C" fn bigint_unary(op: u32, bits: u64, a: u64, to: u8) -> u64 {
    let op = [UnaryOp::Neg, UnaryOp::Not, UnaryOp::AsIntN(bits), UnaryOp::AsUintN(bits)][op as usize];
    // SAFETY: the contract of `rt_bigint_unary`; the operand is read before the result is allocated.
    bigint_result(to, |alloc| unsafe { bigint::unary(op, a, alloc) })
}

extern "C" fn bigint_from_number(number: f64, to: u8) -> u64 {
    // SAFETY: `allocate` gives memory of its own.
    bigint_result(to, |alloc| unsafe { bigint::from_number(number, alloc) })
}

unsafe extern "C" fn bigint_from_string(text: *mut u8, to: u8) -> u64 {
    // SAFETY: the contract of `rt_bigint_from_string`; the text is read before the result is allocated.
    bigint_result(to, |alloc| unsafe {
        // A lone surrogate is no digit.
        std::str::from_utf8(bytes(object(text)))
            .map_or(Err(BigIntError::NotDigits), |text| bigint::from_text(text, alloc))
    })
}

unsafe extern "C" fn bigint_to_string(a: u64, radix: u32, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_bigint_to_string`.
    match unsafe { bigint::to_string(a, radix) } {
        Ok(text) => or_throw(string_object::from_utf8(text.as_bytes(), region(to)), string_error),
        Err(failure) => thrown(bigint_error(failure, 0)),
    }
}

throwing! {
    /// `a op b` on `bigint` values, with the operator numbers of [`BinaryOp`].
    fn rt_bigint_binary(op: u32, a: u64, b: u64, region: u8) -> u64 = bigint_binary;
}
throwing! {
    /// `-a` (0), `~a` (1), `BigInt.asIntN(bits, a)` (2) or `BigInt.asUintN(bits, a)` (3).
    fn rt_bigint_unary(op: u32, bits: u64, a: u64, region: u8) -> u64 = bigint_unary;
}
throwing! {
    /// `BigInt(number)`.
    fn rt_bigint_from_number(number: f64, region: u8) -> u64 = bigint_from_number;
}
throwing! {
    /// `BigInt(text)`.
    fn rt_bigint_from_string(text: *mut u8, region: u8) -> u64 = bigint_from_string;
}
throwing! {
    /// `a.toString(radix)`.
    fn rt_bigint_to_string(a: u64, radix: u32, region: u8) -> *mut u8 = bigint_to_string;
}

/// The order of two `bigint` values: −1, 0 or 1.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_compare(a: u64, b: u64) -> i32 {
    // SAFETY: the contract of this function.
    unsafe { bigint::compare(a, b) as i32 }
}

/// The order of a `bigint` and a number: −1, 0 or 1, and a `NaN` when the number is one.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_compare_number(a: u64, number: f64) -> f64 {
    // SAFETY: the contract of this function.
    unsafe { bigint::compare_number(a, number) }.map_or(f64::NAN, |order| f64::from(order as i8))
}

/// `Number(a)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_to_number(a: u64) -> f64 {
    // SAFETY: the contract of this function.
    unsafe { bigint::to_number(a) }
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
    u8::from(id == rt_gc::object::kind::ARRAY || rt_gc::TypeInfo::is_tuple(id))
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

extern "C" fn throw_error(error: *mut u8) -> *mut u8 {
    throw(error);
    std::ptr::null_mut()
}

extern "C" fn checked_cast_fail(expected_type: u32, actual_type: u32) -> *mut u8 {
    let message = format!("The value has the type {actual_type}, not {expected_type}");
    thrown(error(ErrorClass::Type, "ERR_BAD_CAST", &message))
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

extern "C" fn index_gap_fail(index: i64, length: i64) -> *mut u8 {
    let message = format!("The index {index} is past the end of an array of length {length}");
    thrown(error(ErrorClass::Range, "ERR_INDEX_GAP", &message))
}

unsafe extern "C" fn tdz_fail(name: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_tdz_fail`.
    let name = String::from_utf8_lossy(unsafe { bytes(object(name)) });
    let message = format!("Cannot access '{name}' before initialization");
    thrown(error(ErrorClass::Reference, "ERR_TDZ", &message))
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
    /// Throws the `RangeError` of a write past the end of an array.
    fn rt_index_gap_fail(index: i64, length: i64) -> ! = index_gap_fail;
}
throwing! {
    /// Throws the `ReferenceError` of a binding read before its initialization; `name` is a string.
    fn rt_tdz_fail(name: *mut u8) -> ! = tdz_fail;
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

/// Gives the core to the reactor until the turn of the task comes again.
#[unsafe(no_mangle)]
pub extern "C-unwind" fn rt_preempt_yield() {
    preempt::yield_now();
}

extern "C" fn promise_new(type_id: u32, to: u8) -> *mut u8 {
    or_throw(promise::new_promise(type_id, region(to)), memory_error)
}

unsafe extern "C" fn await_promise(state: *mut u8, promise: *mut u8, resume: extern "C-unwind" fn(*mut u8)) -> usize {
    // SAFETY: the contract of `rt_await`.
    match unsafe { promise::wait(state, object(promise), resume) } {
        Ok(()) => DONE,
        Err(PromiseError::Memory(failure)) => thrown(memory_error(failure)).addr(),
        Err(PromiseError::Arena(store)) => arena_store(store),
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

/// Every entry point this crate defines. `rt_need_preempt` is the engine's (D-057).
#[must_use]
pub fn entry_points() -> Vec<EntryPoint> {
    let own = named![
        rt_alloc_heap,
        rt_alloc_arena,
        rt_alloc_array,
        rt_array_grow,
        rt_write_barrier,
        rt_string_from_utf8,
        rt_string_concat,
        rt_string_compare,
        rt_string_utf16_index,
        rt_number_to_string,
        rt_string_to_number,
        rt_bigint_binary,
        rt_bigint_unary,
        rt_bigint_compare,
        rt_bigint_compare_number,
        rt_bigint_from_number,
        rt_bigint_from_string,
        rt_bigint_to_number,
        rt_value_is_array,
        rt_object_freeze,
        rt_object_is_frozen,
        rt_bigint_to_string,
        rt_throw,
        rt_catch,
        rt_personality,
        rt_error_capture,
        rt_error_stack,
        rt_error_stack_limit,
        rt_error_set_stack_limit,
        rt_preempt_yield,
        rt_promise_new,
        rt_promise_resolve,
        rt_promise_reject,
        rt_await,
        rt_microtask_enqueue,
        rt_checked_cast_fail,
        rt_null_assertion_fail,
        rt_overflow_fail,
        rt_stack_check,
        rt_div_zero_fail,
        rt_index_gap_fail,
        rt_tdz_fail,
        rt_property_type_fail,
        rt_arena_violation
    ];
    own.into_iter()
        .chain(string_entry_points())
        .chain(number_entry_points())
        .chain(math_entry_points())
        .chain(uri_entry_points())
        .collect()
}
