//! What a cache asks of a value (066 FR-002): the text that it has as a key, and the bytes that it takes.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use crate::clone_entry::Failure;
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::parcel::Parcel;
use crate::string_methods::new_string;
use crate::unwind::throwing;
use rt_gc::header::Region;

fn refused(failure: Failure) -> *mut u8 {
    thrown(match failure {
        Failure::Made(failure) => string_error(failure),
        Failure::Kind(what) => {
            error(ErrorClass::Type, "ERR_NOT_SENDABLE", &format!("{what} cannot be the argument of a cached function"))
        }
    })
}

unsafe extern "C" fn value_key(value: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_value_key`: a live object.
    match unsafe { Parcel::key_of(object(value)) } {
        Ok(key) => or_throw(new_string(key.as_bytes(), Region::Heap), string_error),
        Err(failure) => refused(failure),
    }
}

throwing! {
    /// A text that says what `value` has, with all that it reaches. Two values have the same one only when they are
    /// equal. A value without a copy throws a `TypeError` with code `ERR_NOT_SENDABLE`.
    fn rt_value_key(value: *mut u8) -> *mut u8 = value_key;
}

/// The bytes that `value` takes in the heap with all that it reaches, and 0 for one that has something without a copy.
///
/// # Safety
///
/// `value` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_value_size(value: *mut u8) -> i64 {
    // SAFETY: the caller's contract.
    unsafe { Parcel::size_of(object(value)) }.map_or(0, |size| i64::try_from(size).unwrap_or(i64::MAX))
}

/// The functions of this module.
pub(crate) fn value_entry_points() -> impl Iterator<Item = EntryPoint> {
    named![rt_value_key, rt_value_size].into_iter()
}
