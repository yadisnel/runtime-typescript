//! The functions of `rt:text` (025) that need the tables of Unicode or of HTML, which `rt-std-text` computes, and the
//! formats of `rt:validate` (048).
//!
//! # Safety
//!
//! As in [`crate::entry`].

use rt_std_text::html;
use rt_std_text::unicode::{self, Granularity};

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::string_methods::{list_of, new_string};
use crate::string_object::bytes;
use crate::unwind::throwing;

unsafe extern "C" fn segments(s: *mut u8, granularity: i32, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_text_segments`.
    let text = unsafe { bytes(object(s)) };
    let granularity = match granularity {
        0 => Granularity::Grapheme,
        1 => Granularity::Word,
        _ => Granularity::Sentence,
    };
    or_throw(list_of(&unicode::segments(text, granularity), region(to)), string_error)
}

unsafe extern "C" fn fold(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_text_fold`.
    let text = unsafe { bytes(object(s)) };
    or_throw(new_string(&unicode::fold(text), region(to)), string_error)
}

unsafe extern "C" fn title(word: *mut u8, tag: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_text_title`.
    let (word, tag) = unsafe { (bytes(object(word)), bytes(object(tag))) };
    // The tag passed `rt_locale_checked`, or is empty.
    let titled = unicode::title(word, std::str::from_utf8(tag).unwrap_or_default());
    or_throw(new_string(&titled, region(to)), string_error)
}

unsafe extern "C" fn unescape(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_text_unescape`.
    let text = unsafe { bytes(object(s)) };
    or_throw(new_string(&html::unescape(text), region(to)), string_error)
}

throwing! {
    /// The graphemes of `s` when `granularity` is 0, its words when it is 1 and its sentences when it is 2, in an array.
    fn rt_text_segments(s: *mut u8, granularity: i32, region: u8) -> *mut u8 = segments;
}
throwing! {
    /// The case folding of `s`.
    fn rt_text_fold(s: *mut u8, region: u8) -> *mut u8 = fold;
}
throwing! {
    /// `word` in title case by the rules of the locale `tag`.
    fn rt_text_title(word: *mut u8, tag: *mut u8, region: u8) -> *mut u8 = title;
}

throwing! {
    /// `s` with the character of each reference of HTML in its place.
    fn rt_text_unescape(s: *mut u8, region: u8) -> *mut u8 = unescape;
}

/// How many cells of a terminal `s` takes.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_text_width(s: *mut u8) -> i64 {
    // SAFETY: the contract of the function.
    i64::try_from(unicode::width(unsafe { bytes(object(s)) })).unwrap_or(i64::MAX)
}

/// Whether `s`, one of the words of `rt_text_segments`, is a word and not what is between two: 1 or 0.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_text_is_word(s: *mut u8) -> i32 {
    // SAFETY: the contract of the function.
    i32::from(unicode::is_word(unsafe { bytes(object(s)) }))
}

/// What the code point `point` is in a word: 0 nothing, 1 a letter, 2 a capital, 3 a number and 4 a mark.
#[unsafe(no_mangle)]
pub extern "C" fn rt_text_class(point: i64) -> i64 {
    u32::try_from(point).map_or(0, |point| unicode::class(point) as i64)
}

/// How many graphemes `s` has.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_text_graphemes(s: *mut u8) -> i64 {
    // SAFETY: the contract of the function.
    i64::try_from(unicode::graphemes(unsafe { bytes(object(s)) })).unwrap_or(i64::MAX)
}

/// 1 when `s` is of the format `name` of `rt:validate`, and 0 when it is not.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_text_has_format(s: *mut u8, name: *mut u8) -> u8 {
    // SAFETY: the contract of the function.
    let (text, name) = unsafe { (bytes(object(s)), bytes(object(name))) };
    u8::from(rt_std_validate::is_format(text, name))
}

pub(crate) fn text_entry_points() -> [EntryPoint; 9] {
    named![
        rt_text_class,
        rt_text_fold,
        rt_text_graphemes,
        rt_text_has_format,
        rt_text_is_word,
        rt_text_segments,
        rt_text_title,
        rt_text_unescape,
        rt_text_width
    ]
}
