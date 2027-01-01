//! The functions of `Regex` of `rt:text`, which `rt-std-text` computes. They take the pattern as its
//! source and its flags: each core keeps the last ones that it compiled, so an object of the program holds two strings
//! and nothing of the runtime that somebody has to free.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::RefCell;
use std::ops::Range;
use std::ptr::NonNull;
use std::rc::Rc;

use rt_gc::header::Region;
use rt_gc::object::{header, kind};
use rt_gc::{Heap, OutOfMemory};
use rt_std_lang::regexp;
use rt_std_text::regex::{Failure as Search, Invalid, Regex};

use crate::alloc::{allocate, new_array, region};
use crate::array::{Array, MatchArray};
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error, string_error};
use crate::image::constant_bytes;
use crate::regex_text::searched;
use crate::string_methods::{list_of, new_string};
use crate::string_object::{MakeError, bytes};
use crate::unwind::{throw, throwing};

/// The patterns that a core keeps compiled. A program that makes them from what it is sent does not fill the memory.
const KEPT: usize = 128;
/// An element of 8 bytes that is no pointer.
const NUMBERS: (u32, u32) = (kind::RAW, 8);
/// The place of a group that took no part in a match.
const NOWHERE: f64 = -1.0;
/// The flag of a search that begins where it is told: `split` does not take it into account.
const STICKY: u8 = b'y';
/// What `rt_regex_test` gives. A function that throws returns 0 only then.
const THROWS: i64 = 0;
const DOES_NOT_MATCH: i64 = 1;
const MATCHES: i64 = 2;

struct Kept {
    source: Box<[u8]>,
    flags: Box<[u8]>,
    regex: Rc<Regex>,
}

thread_local! {
    /// The one used last goes first.
    static COMPILED: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
    /// The patterns whose tables are in the program, which are never given up.
    static KNOWN: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
}

/// Why a function gives nothing.
enum Failure {
    Pattern(Invalid),
    Search(Search),
    Made(MakeError),
}

impl From<Invalid> for Failure {
    fn from(invalid: Invalid) -> Self {
        Self::Pattern(invalid)
    }
}

impl From<Search> for Failure {
    fn from(search: Search) -> Self {
        Self::Search(search)
    }
}

impl From<MakeError> for Failure {
    fn from(made: MakeError) -> Self {
        Self::Made(made)
    }
}

impl From<OutOfMemory> for Failure {
    fn from(memory: OutOfMemory) -> Self {
        Self::Made(MakeError::Memory(memory))
    }
}

type Made = Result<NonNull<u8>, Failure>;

/// The error of a failure.
fn thrown(failure: Failure) -> NonNull<u8> {
    match failure {
        Failure::Pattern(invalid) => error(ErrorClass::Syntax, "ERR_REGEX_SYNTAX", &invalid.to_string()),
        Failure::Search(search @ Search::Steps) => error(ErrorClass::Range, "ERR_REGEX_STEPS", &search.to_string()),
        Failure::Search(search @ Search::TooLong) => {
            error(ErrorClass::Range, crate::string::ERR_STRING_TOO_LONG, &search.to_string())
        }
        Failure::Made(MakeError::Memory(memory)) => memory_error(memory),
        Failure::Made(made) => string_error(made),
    }
}

impl Kept {
    fn new(source: &[u8], flags: &[u8], regex: Regex) -> Self {
        Self { source: source.into(), flags: flags.into(), regex: Rc::new(regex) }
    }

    fn is(&self, source: &[u8], flags: &[u8]) -> bool {
        *self.source == *source && *self.flags == *flags
    }
}

/// The compiled pattern `source` with these flags.
fn compiled(source: &[u8], flags: &[u8]) -> Result<Rc<Regex>, Invalid> {
    let known = COMPILED.with_borrow_mut(|kept| {
        let at = kept.iter().position(|one| one.is(source, flags))?;
        kept[..=at].rotate_right(1);
        Some(Rc::clone(&kept[0].regex))
    });
    if let Some(regex) = known {
        return Ok(regex);
    }
    let known = KNOWN.with_borrow(|known| Some(Rc::clone(&known.iter().find(|one| one.is(source, flags))?.regex)));
    if let Some(regex) = known {
        return Ok(regex);
    }
    let kept_now = Kept::new(source, flags, Regex::new(source, flags)?);
    let regex = Rc::clone(&kept_now.regex);
    COMPILED.with_borrow_mut(|kept| {
        if kept.len() == KEPT {
            kept.pop();
        }
        kept.insert(0, kept_now);
    });
    Ok(regex)
}

/// A count or a place that the program gives; a negative one is the first of these two values.
fn count(number: i64, negative: usize) -> usize {
    if number < 0 { negative } else { usize::try_from(number).unwrap_or(usize::MAX) }
}

/// The array of the two ends of each place.
fn ends_of(places: impl ExactSizeIterator<Item = Option<Range<usize>>>, to: u8) -> Made {
    let capacity = i64::try_from(places.len()).map_or(i64::MAX, |places| places.saturating_mul(2));
    let list = new_array(kind::ARRAY, NUMBERS, capacity, region(to))?;
    let array = list.cast::<Array>().as_ptr();
    let ends = places.flat_map(|place| {
        // A string has less than 2^32 units.
        let end = |at: usize| u32::try_from(at).map_or(f64::MAX, f64::from);
        place.map_or([NOWHERE; 2], |place| [end(place.start), end(place.end)])
    });
    for (at, end) in ends.enumerate() {
        // SAFETY: a new array with room for two numbers of each place.
        unsafe { (*array).elements.cast::<[u8; size_of::<f64>()]>().add(at).write(end.to_ne_bytes()) };
    }
    // SAFETY: the numbers up to the capacity are written.
    unsafe { (*array).length = capacity };
    Ok(list)
}

unsafe extern "C" fn names(source: *mut u8, flags: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_regex_names`.
    let (source, flags) = unsafe { (bytes(object(source)), bytes(object(flags))) };
    let made = || Ok(list_of(&compiled(source, flags)?.names(), region(to))?);
    or_throw(made(), thrown)
}

unsafe extern "C" fn test(source: *mut u8, flags: *mut u8, text: *mut u8) -> i64 {
    // SAFETY: the contract of `rt_regex_test`.
    let (source, flags) = unsafe { (bytes(object(source)), bytes(object(flags))) };
    let found = || {
        let regex = compiled(source, flags)?;
        // SAFETY: the contract of `rt_regex_test`.
        Ok(unsafe { searched(object(text), |text| regex.test(text)) }?)
    };
    match found() {
        Ok(true) => MATCHES,
        Ok(false) => DOES_NOT_MATCH,
        Err(failure) => {
            throw(thrown(failure).as_ptr());
            THROWS
        }
    }
}

unsafe extern "C" fn matches(source: *mut u8, flags: *mut u8, text: *mut u8, from: i64, most: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_regex_matches`.
    let (source, flags) = unsafe { (bytes(object(source)), bytes(object(flags))) };
    let made = || {
        let regex = compiled(source, flags)?;
        let (from, most) = (count(from, 0), count(most, usize::MAX));
        // SAFETY: the contract of `rt_regex_matches`.
        let found = unsafe { searched(object(text), |text| regex.matches(text, from, most, true)) }?;
        ends_of(found.concat().into_iter(), to)
    };
    or_throw(made(), thrown)
}

unsafe extern "C" fn split(source: *mut u8, flags: *mut u8, text: *mut u8, limit: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_regex_split`.
    let (source, flags) = unsafe { (bytes(object(source)), bytes(object(flags))) };
    let made = || {
        let flags: Vec<u8> = flags.iter().copied().filter(|flag| *flag != STICKY).collect();
        let regex = compiled(source, &flags)?;
        // SAFETY: the contract of `rt_regex_split`.
        let pieces = unsafe { searched(object(text), |text| regex.split(text, count(limit, usize::MAX))) }?;
        ends_of(pieces.into_iter(), to)
    };
    or_throw(made(), thrown)
}

unsafe extern "C" fn replace(
    source: *mut u8,
    flags: *mut u8,
    text: *mut u8,
    replacement: *mut u8,
    from: i64,
    all: u8,
    to: u8,
) -> *mut u8 {
    // SAFETY: the contract of `rt_regex_replace`.
    let (source, flags, replacement) =
        unsafe { (bytes(object(source)), bytes(object(flags)), bytes(object(replacement))) };
    let made = || {
        let most = if all == 0 { 1 } else { usize::MAX };
        let regex = compiled(source, flags)?;
        // SAFETY: the contract of `rt_regex_replace`.
        let replaced =
            unsafe { searched(object(text), |text| regex.replace(text, replacement, count(from, 0), most)) }?;
        Ok(new_string(&replaced, region(to))?)
    };
    or_throw(made(), thrown)
}

unsafe extern "C" fn escape(text: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_regex_escape`.
    let text = unsafe { bytes(object(text)) };
    or_throw(new_string(&regexp::escape(text), region(to)).map_err(Failure::from), thrown)
}

unsafe extern "C" fn source_text(source: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_regex_source`.
    let source = unsafe { bytes(object(source)) };
    or_throw(new_string(&regexp::source_text(source), region(to)).map_err(Failure::from), thrown)
}

unsafe extern "C" fn match_list(list: *mut u8, record: *mut u8, to: u8) -> *mut u8 {
    or_throw(match_array(object(list), object(record), region(to)).map_err(Failure::from), thrown)
}

/// An array with the elements of `list`, and `record` behind.
fn match_array(list: NonNull<u8>, record: NonNull<u8>, region: Region) -> Result<NonNull<u8>, OutOfMemory> {
    let _alive = (Heap::root(list), Heap::root(record));
    let made = allocate(kind::MATCH, size_of::<MatchArray>(), region)?;
    // SAFETY: a new object of that size, and a live array. Nothing is older than the new object, so there is no
    // barrier.
    unsafe {
        let (from, to) = (list.cast::<Array>().as_ref(), made.cast::<MatchArray>().as_mut());
        to.array.length = from.length;
        to.array.capacity = from.capacity;
        to.array.elements = from.elements;
        to.record = record.as_ptr();
    }
    Ok(made)
}

/// The object behind `list` that `rt_match_list` gave it, or null for any other array.
///
/// # Safety
///
/// `list` is a live array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_match_record(list: *mut u8) -> *mut u8 {
    // SAFETY: the contract of this function. The kind says that it is a `MatchArray`.
    unsafe {
        match header(object(list)).type_id() {
            kind::MATCH => (*object(list).cast::<MatchArray>().as_ptr()).record,
            _ => std::ptr::null_mut(),
        }
    }
}

/// `at`, a place of `list`, as the number of a group: -1 for a list that is not the array of a match, as a copy with
/// some of its groups, where the places are others.
///
/// # Safety
///
/// `list` is a live array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_group_place(list: *mut u8, at: i64) -> i64 {
    // SAFETY: the contract of this function.
    if unsafe { header(object(list)).type_id() } == kind::MATCH { at } else { -1 }
}

throwing! {
    /// An array with the elements of `list` and the object `record` behind. `list` is not used any more.
    fn rt_match_list(list: *mut u8, record: *mut u8, region: u8) -> *mut u8 = match_list;
}
throwing! {
    /// `RegExp.escape(s)`.
    fn rt_regex_escape(s: *mut u8, region: u8) -> *mut u8 = escape;
}
throwing! {
    /// The pattern `source` as it can be between two slashes.
    fn rt_regex_source(source: *mut u8, region: u8) -> *mut u8 = source_text;
}
throwing! {
    /// The name of each group of the pattern `source` with the flags `flags`, empty for one without a name. It throws
    /// `ERR_REGEX_SYNTAX` when it is no pattern.
    fn rt_regex_names(source: *mut u8, flags: *mut u8, region: u8) -> *mut u8 = names;
}
throwing! {
    /// 2 when the pattern matches somewhere in `s`, and 1 when it does not.
    fn rt_regex_test(source: *mut u8, flags: *mut u8, s: *mut u8) -> i64 = test;
}
throwing! {
    /// The first `most` matches of `s` from the unit `from` on, or all of them when `most` is negative: the two ends of
    /// each one and then those of each of its groups, -1 for a group that took no part.
    fn rt_regex_matches(source: *mut u8, flags: *mut u8, s: *mut u8, from: i64, most: i64, region: u8) -> *mut u8 =
        matches;
}
throwing! {
    /// The first `limit` pieces of `s.split(pattern)`, or all of them when `limit` is negative, as the two ends of each
    /// one; -1 for a group that took no part.
    fn rt_regex_split(source: *mut u8, flags: *mut u8, s: *mut u8, limit: i64, region: u8) -> *mut u8 = split;
}
throwing! {
    /// `s` with `by` in place of its first match from the unit `from` on, or of all of them when `all` is not 0.
    fn rt_regex_replace(
        source: *mut u8,
        flags: *mut u8,
        s: *mut u8,
        by: *mut u8,
        from: i64,
        all: u8,
        region: u8
    ) -> *mut u8 = replace;
}

/// Keeps in this core the pattern `source` with the flags `flags`, whose tables the compiler made: `tables` is a
/// constant of the program.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_regex_known(source: *mut u8, flags: *mut u8, tables: *mut u8) {
    // SAFETY: the contract of the function.
    let (source, flags, tables) =
        unsafe { (bytes(object(source)), bytes(object(flags)), constant_bytes(object(tables))) };
    let Some(regex) = Regex::with_tables(source, flags, tables) else { return };
    KNOWN.with_borrow_mut(|known| {
        if !known.iter().any(|one| one.is(source, flags)) {
            known.push(Kept::new(source, flags, regex));
        }
    });
}

pub(crate) fn regex_entry_points() -> [EntryPoint; 11] {
    named![
        rt_group_place,
        rt_match_list,
        rt_match_record,
        rt_regex_escape,
        rt_regex_known,
        rt_regex_matches,
        rt_regex_names,
        rt_regex_replace,
        rt_regex_source,
        rt_regex_split,
        rt_regex_test
    ]
}
