//! `JSON.parse` (019 FR-009), over the reader of `rt-std-json`, and what compiled code asks of the objects it makes.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::borrow::BorrowMut;
use std::ptr::NonNull;

use rt_gc::OutOfMemory;
use rt_gc::object::header;
use rt_std_json::{Index, Kind, Reader, State, SyntaxError};

use crate::dynamic::{
    Dynamic, Unknown, add_object, list_length, new_list, push_undefined, set_unknown, unknown_element, unknown_elements,
};
use crate::entry::{DONE, EntryPoint, named, object, rt_array_lock, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error, string_error};
use crate::header::Region;
use crate::json_read::json_read_entry_points;
use crate::json_write::json_write_entry_points;
use crate::string_object::{MakeError, bytes, from_wtf8};
use crate::unwind::throwing;

/// Why a text gave no value.
pub(crate) enum Failure {
    Syntax(SyntaxError),
    Make(MakeError),
}

impl From<SyntaxError> for Failure {
    fn from(error: SyntaxError) -> Self {
        Self::Syntax(error)
    }
}

impl From<MakeError> for Failure {
    fn from(error: MakeError) -> Self {
        Self::Make(error)
    }
}

impl From<OutOfMemory> for Failure {
    fn from(error: OutOfMemory) -> Self {
        Self::Make(error.into())
    }
}

/// An array or an object that has not ended.
#[derive(Clone, Copy)]
enum Open {
    Array(NonNull<u8>),
    Object(Dynamic),
}

/// Adds the value of `text` to `made`, an array of `unknown`. Each value goes in its container before it gets what it
/// has, so everything can be reached from `made`.
///
/// # Safety
///
/// `made` is a live array of `unknown` of the heap that the caller keeps alive.
unsafe fn parse(text: &[u8], made: NonNull<u8>) -> Result<(), Failure> {
    let index = Index::new(text)?;
    let mut reader = Reader::new(text, &index);
    // SAFETY: the caller's contract.
    unsafe { read_value(&mut reader, made) }?;
    Ok(reader.finish()?)
}

/// Adds the next value of `reader` to `made`.
///
/// # Safety
///
/// That of [`parse`].
pub(crate) unsafe fn read_value<S: BorrowMut<State>>(
    reader: &mut Reader<'_, S>,
    made: NonNull<u8>,
) -> Result<(), Failure> {
    // SAFETY: the caller's contract.
    let list = unsafe { header(made) }.type_id();
    let mut open: Vec<Open> = Vec::new();
    // SAFETY: the caller's contract.
    let mut place = (made, unsafe { push_undefined(made) }?);
    loop {
        // SAFETY: `place` is an element of an array that `made` reaches, and the value is live.
        let store = |value| unsafe { set_unknown(place.0, place.1, value) };
        match reader.kind()? {
            Kind::Array => {
                reader.array()?;
                let array = new_list(list)?;
                store(Unknown::object(array));
                open.push(Open::Array(array));
            }
            Kind::Object => {
                reader.object()?;
                open.push(Open::Object(Dynamic::new(list, |object| store(Unknown::object(object)))?));
            }
            _ => store(scalar(reader)?),
        }
        let Some(next) = next_place(reader, &mut open)? else { return Ok(()) };
        place = next;
    }
}

fn scalar<S: BorrowMut<State>>(reader: &mut Reader<'_, S>) -> Result<Unknown, Failure> {
    Ok(match reader.kind()? {
        Kind::Boolean => Unknown::boolean(reader.boolean()?),
        Kind::Number => Unknown::number(reader.number()?.to_f64()),
        Kind::String => Unknown::object(from_wtf8(&reader.string()?, Region::Heap)?),
        _ => {
            reader.null()?;
            Unknown::NULL
        }
    })
}

/// Where the next value goes, after the containers that end before it; none when the outermost one ends.
fn next_place<S: BorrowMut<State>>(
    reader: &mut Reader<'_, S>,
    open: &mut Vec<Open>,
) -> Result<Option<(NonNull<u8>, usize)>, Failure> {
    while let Some(innermost) = open.last().copied() {
        match innermost {
            Open::Array(array) if reader.element()? => {
                // SAFETY: an array of `unknown` that has not ended, which the caller of `parse` keeps alive.
                return Ok(Some((array, unsafe { push_undefined(array) }?)));
            }
            Open::Array(_) => {}
            Open::Object(object) => {
                if let Some(key) = reader.key()? {
                    return Ok(Some((object.values(), object.place(&key)?)));
                }
                object.order()?;
            }
        }
        open.pop();
    }
    Ok(None)
}

/// The `SyntaxError` that says what is wrong in `text` and where.
pub(crate) fn syntax_error(text: &[u8], failure: SyntaxError) -> NonNull<u8> {
    let (line, column) = failure.line_and_column(text);
    let message = format!("JSON at line {line}, column {column}: {}", failure.problem);
    error(ErrorClass::Syntax, failure.problem.code(), &message)
}

unsafe extern "C" fn json_parse(text: *mut u8, made: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_parse`: the caller keeps the string and the array alive.
    let (text, parsed) = unsafe {
        let text = bytes(object(text));
        (text, parse(text, object(made)))
    };
    let failure = match parsed {
        Ok(()) => return DONE,
        Err(Failure::Make(failure)) => string_error(failure),
        Err(Failure::Syntax(failure)) => syntax_error(text, failure),
    };
    thrown(failure).addr()
}

throwing! {
    /// Adds to `made`, an empty array of `unknown` of the heap, the value of `JSON.parse(text)`.
    fn rt_json_parse(text: *mut u8, made: *mut u8) -> () = json_parse;
}

unsafe extern "C" fn json_object(keys: *mut u8, values: *mut u8, made: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_object`: the caller keeps the three arrays alive.
    match unsafe { add_object((object(keys), object(values)), object(made)) } {
        Ok(()) => DONE,
        Err(failure) => thrown(string_error(failure)).addr(),
    }
}

throwing! {
    /// Adds to `made`, an array of `unknown` of the heap, an object with the strings of the array `keys` as its keys and
    /// the elements of `values`, an array of `unknown`, as their values.
    fn rt_json_object(keys: *mut u8, values: *mut u8, made: *mut u8) -> () = json_object;
}

/// The array of the keys of `value`, an object that `JSON.parse` made, or null for any other object. Only the object
/// writes it.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_dynamic_keys(value: *mut u8) -> *mut u8 {
    // SAFETY: the contract of this function.
    unsafe { Dynamic::of(object(value)) }.map_or(std::ptr::null_mut(), |found| found.keys().as_ptr())
}

/// The array of its values, in the order of its keys, or null.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_dynamic_values(value: *mut u8) -> *mut u8 {
    // SAFETY: the contract of this function.
    unsafe { Dynamic::of(object(value)) }.map_or(std::ptr::null_mut(), |found| found.values().as_ptr())
}

/// The place of `key` among the keys of `value`: −1 when it does not have it, and −2 when `JSON.parse` did not make it.
///
/// # Safety
///
/// `value` is a live object and `key` a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_dynamic_find(value: *mut u8, key: *mut u8) -> i64 {
    // SAFETY: the contract of this function.
    let Some(found) = (unsafe { Dynamic::of(object(value)) }) else { return -2 };
    // SAFETY: as above.
    let place = found.find(unsafe { bytes(object(key)) });
    place.and_then(|at| i64::try_from(at).ok()).unwrap_or(-1)
}

/// The number of elements of `value`, an array or a tuple; −1 for any other object.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_list_length(value: *mut u8) -> i64 {
    // SAFETY: the contract of this function.
    unsafe { list_length(object(value)) }.unwrap_or(-1)
}

unsafe extern "C" fn unknown_list(value: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_unknown_list`.
    match unsafe { unknown_elements(object(value)) } {
        Ok(Some(list)) => {
            if list.as_ptr() != value {
                // SAFETY: the array that was just made.
                unsafe { rt_array_lock(list.as_ptr()) };
            }
            list.as_ptr()
        }
        Ok(None) => thrown(error(ErrorClass::Type, "ERR_BAD_CAST", "The value is not an array")),
        Err(failure) => thrown(memory_error(failure)),
    }
}

throwing! {
    /// The elements of `value`, an array or a tuple, as an array of `unknown`: itself when it is one, and else a new
    /// one that no write may change. Any other object throws a `TypeError` with code `ERR_BAD_CAST`.
    fn rt_unknown_list(value: *mut u8) -> *mut u8 = unknown_list;
}

unsafe extern "C" fn json_element(value: *mut u8, at: i64, made: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_element`: the caller keeps the list and the array alive.
    unsafe {
        let element = usize::try_from(at).map_or(Unknown::UNDEFINED, |at| unknown_element(object(value), at));
        match push_undefined(object(made)) {
            Ok(place) => {
                set_unknown(object(made), place, element);
                DONE
            }
            Err(failure) => thrown(memory_error(failure)).addr(),
        }
    }
}

throwing! {
    /// Adds to `made`, an array of `unknown` of the region of `value`, the element `at` that `value`, an array or a tuple, has now:
    /// `undefined` past its end.
    fn rt_json_element(value: *mut u8, at: i64, made: *mut u8) -> () = json_element;
}

/// The functions of this module, of [`crate::json_read`] and of [`crate::json_write`].
pub(crate) fn json_entry_points() -> impl Iterator<Item = EntryPoint> {
    let own = named![
        rt_dynamic_find,
        rt_dynamic_keys,
        rt_dynamic_values,
        rt_json_element,
        rt_json_object,
        rt_json_parse,
        rt_list_length,
        rt_unknown_list
    ];
    own.into_iter().chain(json_read_entry_points()).chain(json_write_entry_points())
}
