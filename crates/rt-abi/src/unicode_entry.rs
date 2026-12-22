//! The members of `String` that need the tables of Unicode (019 FR-004), which `rt-std-lang` computes.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use rt_std_lang::{locale, string};

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::string_methods::new_string;
use crate::string_object::{bytes, fits};
use crate::unwind::throwing;

unsafe extern "C" fn normalize(s: *mut u8, form: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_normalize`.
    let (text, form) = unsafe { (bytes(object(s)), bytes(object(form))) };
    let Some(form) = string::form(form) else {
        let message = "The normalization form is not NFC, NFD, NFKC or NFKD";
        return thrown(error(ErrorClass::Range, "ERR_NORMAL_FORM", message));
    };
    match string::normalize(text, form) {
        Some(normal) => or_throw(new_string(&normal, region(to)), string_error),
        // SAFETY: a live string.
        None if unsafe { fits(object(s), region(to)) } => s,
        None => or_throw(new_string(text, region(to)), string_error),
    }
}

unsafe extern "C" fn to_locale_case(s: *mut u8, tag: *mut u8, upper: u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_to_locale_case`.
    let (text, tag) = unsafe { (bytes(object(s)), bytes(object(tag))) };
    // The tag passed `rt_locale_checked`, or is empty.
    let mapped = string::to_locale_case(text, std::str::from_utf8(tag).unwrap_or_default(), upper != 0);
    or_throw(new_string(&mapped, region(to)), string_error)
}

unsafe extern "C" fn checked(tag: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_locale_checked`.
    let text = unsafe { bytes(object(tag)) };
    if std::str::from_utf8(text).is_ok_and(locale::is_well_formed) {
        return tag;
    }
    thrown(error(ErrorClass::Range, "ERR_LOCALE", "The tag of a locale is not well formed"))
}

throwing! {
    /// `s.normalize(form)`.
    fn rt_string_normalize(s: *mut u8, form: *mut u8, region: u8) -> *mut u8 = normalize;
}
throwing! {
    /// `s.toLocaleUpperCase(tag)`, or `s.toLocaleLowerCase(tag)` when `upper` is 0; an empty tag has no rules of its own.
    fn rt_string_to_locale_case(s: *mut u8, tag: *mut u8, upper: u8, region: u8) -> *mut u8 = to_locale_case;
}
throwing! {
    /// `tag`, when it is the tag of a locale.
    fn rt_locale_checked(tag: *mut u8) -> *mut u8 = checked;
}

pub(crate) fn unicode_entry_points() -> [EntryPoint; 3] {
    named![rt_locale_checked, rt_string_normalize, rt_string_to_locale_case]
}
