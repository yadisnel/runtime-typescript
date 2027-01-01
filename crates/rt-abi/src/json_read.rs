//! The reader of `rt-std-json` for the decoders that the compiler makes for each type and for `std/json`.
//!
//! A reader is a text and an array of `i64` that the program holds: the state, the last value read, and the marks of
//! the index. Each function takes both. One that reads a scalar leaves it in the array and says how it went, since the
//! value itself may be 0, which says here that the function throws.
//!
//! # Safety
//!
//! As in [`crate::entry`]. The text is always the one that `rt_json_read_open` indexed in that array.

use std::ptr::NonNull;

use rt_std_json::{Index, Kind, NumberError, Reader, State, SyntaxError};

use crate::alloc::{grow, region};
use crate::array::Array;
use crate::decimal::Decimal;
use crate::decimal_entry;
use crate::decimal_math::parse;
use crate::entry::{DONE, EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error, string_error};
use crate::json_entry::{Failure, read_value, syntax_error};
use crate::json_paths::{paths_of, without_repeated};
use crate::object::kind;
use crate::string_methods::list_of;
use crate::string_object::{bytes, from_wtf8};
use crate::unwind::{FAILED, Words, throwing};

/// The elements of an array of `i64`.
const LONGS: (u32, u32) = (kind::RAW, 8);
/// The words of the state, of the last value read, of the number of marks, of the bytes of the text and of how many of
/// them were read again. The marks go after them, two in a word.
const STATE: usize = size_of::<State>() / 8;
const VALUE: usize = STATE;
const COUNT: usize = STATE + 1;
const LENGTH: usize = STATE + 2;
const AGAIN: usize = STATE + 3;
const MARKS: usize = STATE + 4;
/// How many bytes of a text a decoder may read again to try the members of its unions: this many for each byte of the
/// text, or [`LEAST_AGAIN`] for a short one. A union inside its own members doubles what is read at each level.
const MOST_AGAIN: usize = 256;
const LEAST_AGAIN: usize = 1 << 20;

/// What a function that reads a scalar says of it.
const THROWS: i64 = 0;
const READ: i64 = 1;
const NOT_INTEGER: i64 = 2;
const OUT_OF_RANGE: i64 = 3;
/// What `rt_json_read_more` says.
const HAS_MORE: i64 = 1;
const HAS_ENDED: i64 = 2;
/// The place of a key that no name is.
const NO_NAME: i64 = 1;

/// The parts of an array that holds a reader.
struct Held<'a> {
    state: &'a mut State,
    value: &'a mut i64,
    /// The bytes that were read again.
    again: &'a mut i64,
    /// The bytes of the text.
    length: usize,
    marks: &'a [u32],
}

impl Held<'_> {
    /// The byte where the value after `mark` marks starts.
    fn byte_at(&self, mark: usize) -> usize {
        self.marks.get(mark).map_or(self.length, |byte| *byte as usize)
    }

    /// Whether the decoder read the text again too many times.
    fn is_tired(&self) -> bool {
        let most = self.length.saturating_mul(MOST_AGAIN).max(LEAST_AGAIN);
        usize::try_from(*self.again).is_ok_and(|again| again > most)
    }
}

/// The reader that `array` holds.
///
/// # Safety
///
/// `rt_json_read_open` filled `array`, which nothing else reads or writes meanwhile.
unsafe fn held<'a>(array: *mut u8) -> Held<'a> {
    // SAFETY: the caller's contract: the array has the state, the value, the number of marks and the marks, in memory
    // aligned to 8 bytes, and the state is of integers and a boolean that only the reader writes.
    unsafe {
        let array = object(array).cast::<Array>().as_ref();
        let words = object(array.elements).cast::<i64>().as_ptr();
        let count = usize::try_from(words.add(COUNT).read()).unwrap_or(0);
        Held {
            state: &mut *words.cast::<State>(),
            value: &mut *words.add(VALUE),
            again: &mut *words.add(AGAIN),
            length: usize::try_from(words.add(LENGTH).read()).unwrap_or(0),
            marks: std::slice::from_raw_parts(words.add(MARKS).cast::<u32>(), count),
        }
    }
}

/// Runs `read` with the reader of `text` and `array`, and gives what it says; an error is thrown.
///
/// # Safety
///
/// Those of [`held`], and `text` is the live string that was indexed.
unsafe fn reading<'a, T>(
    (text, array): (*mut u8, *mut u8),
    failed: T,
    read: impl FnOnce(&mut Reader<'a, &'a mut State>, &'a mut i64) -> Result<T, Failure>,
) -> T {
    // SAFETY: the caller's contract.
    let (text, held) = unsafe { (bytes(object(text)), held(array)) };
    if held.is_tired() {
        let message = "JSON: a union whose types no property tells apart reads the text too many times";
        thrown(error(ErrorClass::Syntax, "ERR_JSON_UNION", message));
        return failed;
    }
    match read(&mut Reader::over(text, held.marks, held.state), held.value) {
        Ok(found) => found,
        Err(failure) => {
            thrown(failure_error(text, failure));
            failed
        }
    }
}

fn failure_error(text: &[u8], failure: Failure) -> NonNull<u8> {
    match failure {
        Failure::Make(failure) => string_error(failure),
        Failure::Syntax(failure) => syntax_error(text, failure),
    }
}

unsafe extern "C" fn open(text: *mut u8, array: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_read_open`.
    let text = unsafe { bytes(object(text)) };
    let index = match Index::new(text) {
        Ok(index) => index,
        Err(failure) => return thrown(syntax_error(text, failure)).addr(),
    };
    let marks = index.marks();
    let words = MARKS + marks.len().div_ceil(2);
    let length = i64::try_from(words).unwrap_or(i64::MAX);
    // SAFETY: a live array of `i64` that the caller keeps alive; it has room for the words after it grows.
    unsafe {
        if let Err(failure) = grow(object(array), LONGS, length) {
            return thrown(memory_error(failure)).addr();
        }
        let array = object(array).cast::<Array>().as_mut();
        let first = object(array.elements).cast::<i64>().as_ptr();
        first.write_bytes(0, words);
        first.cast::<State>().write(State::default());
        first.add(COUNT).write(i64::try_from(marks.len()).unwrap_or(i64::MAX));
        first.add(LENGTH).write(i64::try_from(text.len()).unwrap_or(i64::MAX));
        first.add(MARKS).cast::<u32>().copy_from_nonoverlapping(marks.as_ptr(), marks.len());
        array.length = length;
    }
    DONE
}

unsafe extern "C" fn next(text: *mut u8, array: *mut u8) -> i64 {
    // SAFETY: the contract of `rt_json_read_next`.
    unsafe {
        reading((text, array), THROWS, |reader, _| {
            Ok(match reader.kind()? {
                Kind::Null => 1,
                Kind::Boolean => 2,
                Kind::Number => 3,
                Kind::String => 4,
                Kind::Array => 5,
                Kind::Object => 6,
            })
        })
    }
}

unsafe extern "C" fn scalar(text: *mut u8, array: *mut u8) -> i64 {
    // SAFETY: the contract of `rt_json_read_scalar`.
    unsafe {
        reading((text, array), THROWS, |reader, value| {
            *value = match reader.kind()? {
                Kind::Boolean => reader.boolean()?.into(),
                Kind::Number => {
                    let number = reader.number()?.to_f64();
                    *value = number.to_bits().cast_signed();
                    return Ok(if number.is_finite() { READ } else { OUT_OF_RANGE });
                }
                _ => {
                    reader.null()?;
                    0
                }
            };
            Ok(READ)
        })
    }
}

unsafe extern "C" fn integer(text: *mut u8, array: *mut u8, bits: i32, is_unsigned: u8) -> i64 {
    let (least, greatest) = match (bits, is_unsigned) {
        (64, 0) => (i64::MIN.into(), i64::MAX.into()),
        (64, _) => (0, u64::MAX.into()),
        (bits, 0) => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
        (bits, _) => (0, (1i128 << bits) - 1),
    };
    // SAFETY: the contract of `rt_json_read_integer`.
    unsafe {
        reading((text, array), THROWS, |reader, value| {
            Ok(match reader.number()?.as_integer(least, greatest) {
                Ok(number) => {
                    // The low bits of a `u64` over the largest `i64` are its bits.
                    *value =
                        i64::try_from(number).unwrap_or_else(|_| u64::try_from(number).map_or(0, u64::cast_signed));
                    READ
                }
                Err(NumberError::NotInteger) => NOT_INTEGER,
                Err(NumberError::OutOfRange) => OUT_OF_RANGE,
            })
        })
    }
}

unsafe extern "C" fn text(text: *mut u8, array: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_json_read_text`.
    unsafe {
        reading((text, array), std::ptr::null_mut(), |reader, _| Ok(from_wtf8(&reader.string()?, region(to))?.as_ptr()))
    }
}

unsafe extern "C" fn raw(text: *mut u8, array: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_json_read_raw`.
    unsafe {
        reading((text, array), std::ptr::null_mut(), |reader, _| Ok(from_wtf8(reader.raw()?, region(to))?.as_ptr()))
    }
}

unsafe extern "C" fn enter(text: *mut u8, array: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_read_enter`.
    unsafe {
        reading((text, array), 0, |reader, _| {
            if reader.kind()? == Kind::Object {
                reader.object()?;
            } else {
                reader.array()?;
            }
            Ok(DONE)
        })
    }
}

unsafe extern "C" fn more(text: *mut u8, array: *mut u8) -> i64 {
    // SAFETY: the contract of `rt_json_read_more`.
    unsafe { reading((text, array), THROWS, |reader, _| Ok(if reader.more()? { HAS_MORE } else { HAS_ENDED })) }
}

unsafe extern "C" fn key(text: *mut u8, array: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_json_read_key`.
    unsafe {
        reading((text, array), std::ptr::null_mut(), |reader, _| Ok(from_wtf8(&reader.name()?, region(to))?.as_ptr()))
    }
}

unsafe extern "C" fn place(text: *mut u8, array: *mut u8, names: *mut u8) -> i64 {
    // SAFETY: the contract of `rt_json_read_place`: `names` is a live string.
    unsafe {
        let names = bytes(object(names));
        reading((text, array), THROWS, |reader, _| {
            let key = reader.name()?;
            let found = names.split(|byte| *byte == b'\n').position(|name| is_name(name, &key));
            Ok(found.and_then(|at| i64::try_from(at).ok()).map_or(NO_NAME, |at| at + NO_NAME + 1))
        })
    }
}

/// Whether `key` is the name that `written` has, in which `\n` and `\\` are a line feed and a backslash.
fn is_name(written: &[u8], key: &[u8]) -> bool {
    if !written.contains(&b'\\') {
        return written == key;
    }
    let mut left = key;
    let mut rest = written.iter();
    while let Some(byte) = rest.next() {
        let wanted = match (byte, if *byte == b'\\' { rest.next() } else { None }) {
            (_, Some(b'n')) => b'\n',
            (_, Some(escaped)) => *escaped,
            (byte, None) => *byte,
        };
        let Some((first, others)) = left.split_first() else { return false };
        if *first != wanted {
            return false;
        }
        left = others;
    }
    left.is_empty()
}

unsafe extern "C" fn skip(text: *mut u8, array: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_read_skip`.
    unsafe {
        reading((text, array), 0, |reader, _| {
            reader.skip()?;
            Ok(DONE)
        })
    }
}

unsafe extern "C" fn end(text: *mut u8, array: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_read_end`.
    unsafe {
        reading((text, array), 0, |reader, _| {
            reader.finish()?;
            Ok(DONE)
        })
    }
}

unsafe extern "C" fn unknown(text: *mut u8, array: *mut u8, made: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_read_unknown`: `made` is a live array of `unknown` of the heap.
    unsafe {
        reading((text, array), 0, |reader, _| {
            read_value(reader, object(made))?;
            Ok(DONE)
        })
    }
}

unsafe extern "C" fn paths(text: *mut u8, array: *mut u8, places: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_json_read_paths`: `places` is a live array of strings.
    let (text, held, places) = unsafe {
        let list = object(places).cast::<Array>().as_ref();
        let first = NonNull::new(list.elements).map_or(NonNull::dangling(), NonNull::cast::<NonNull<u8>>);
        let places = std::slice::from_raw_parts(first.as_ptr(), usize::try_from(list.length).unwrap_or(0));
        (bytes(object(text)), held(array), places.iter().map(|place| bytes(*place)).collect::<Vec<_>>())
    };
    let places = places.into_iter().map(|place| {
        let (mark, end) = place.split_at(place.iter().position(|byte| *byte == b'/').unwrap_or(place.len()));
        (mark.iter().fold(0, |mark, digit| mark * 10 + usize::from(digit - b'0')), end)
    });
    // The text was read up to each of the places.
    let paths = paths_of(text, held.marks, &places.collect::<Vec<_>>()).unwrap_or_default();
    or_throw(list_of(&paths, region(to)), string_error)
}

unsafe extern "C" fn unique(text: *mut u8, array: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_json_read_unique`.
    let (written, held) = unsafe { (bytes(object(text)), held(array)) };
    match without_repeated(written, held.marks) {
        Ok(None) => text,
        Ok(Some(shorter)) => or_throw(from_wtf8(&shorter, region(to)), string_error),
        Err(failure) => thrown(syntax_error(written, failure)),
    }
}

unsafe extern "C" fn is_decimal(text: *mut u8, array: *mut u8) -> i64 {
    // SAFETY: the contract of `rt_json_read_is_decimal`.
    unsafe {
        reading((text, array), THROWS, |reader, _| {
            let (mark, depth) = reader.place();
            let made = decimal_of(reader)?;
            reader.go_back(mark, depth);
            Ok(if made.is_some() { READ } else { OUT_OF_RANGE })
        })
    }
}

unsafe extern "C" fn decimal(text: *mut u8, array: *mut u8) -> Words {
    // SAFETY: the contract of `rt_json_read_decimal`.
    unsafe {
        reading((text, array), FAILED, |reader, _| {
            // What is no decimal was refused by `rt_json_read_is_decimal`.
            Ok(decimal_entry::words(decimal_of(reader)?.unwrap_or_default()))
        })
    }
}

/// The decimal that the next value, a number or a string, writes.
fn decimal_of(reader: &mut Reader<'_, &mut State>) -> Result<Option<Decimal>, SyntaxError> {
    if reader.kind()? == Kind::Number {
        return Ok(parse(reader.number()?.text().as_bytes()).ok());
    }
    Ok(parse(&reader.string()?).ok())
}

/// Takes a reader back to where it had `mark` marks before it and `depth` arrays and objects open.
///
/// # Safety
///
/// `reader` was filled by `rt_json_read_open`, and it was there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_json_read_back(reader: *mut u8, mark: i64, depth: i64) {
    // SAFETY: the contract of this function.
    let held = unsafe { held(reader) };
    let mark = usize::try_from(mark).unwrap_or(0);
    let again = held.byte_at(held.state.mark()).saturating_sub(held.byte_at(mark));
    *held.again = held.again.saturating_add(i64::try_from(again).unwrap_or(i64::MAX));
    held.state.go_back(mark, usize::try_from(depth).unwrap_or(0));
}

throwing! {
    /// Indexes `text` and leaves in `reader`, an empty array of `i64`, a reader at its start.
    fn rt_json_read_open(text: *mut u8, reader: *mut u8) -> () = open;
}
throwing! {
    /// What the next value is: 1 `null`, 2 a boolean, 3 a number, 4 a string, 5 an array and 6 an object.
    fn rt_json_read_next(text: *mut u8, reader: *mut u8) -> i64 = next;
}
throwing! {
    /// Reads `null`, a boolean or a number. It leaves 0 or 1, or the bits of the `f64`, in the word 11 of `reader`, and
    /// gives 1, or 3 for a number over the largest `f64`.
    fn rt_json_read_scalar(text: *mut u8, reader: *mut u8) -> i64 = scalar;
}
throwing! {
    /// Reads a number as an integer of `bits` bits and leaves it in the word 11 of `reader`. It gives 1; 2 for a number
    /// with decimals and 3 for one that the type does not hold.
    fn rt_json_read_integer(text: *mut u8, reader: *mut u8, bits: i32, is_unsigned: u8) -> i64 = integer;
}
throwing! {
    /// Reads a string.
    fn rt_json_read_text(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8 = self::text;
}
throwing! {
    /// Goes over a value and gives its text as it is written.
    fn rt_json_read_raw(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8 = raw;
}
throwing! {
    /// Enters an array or an object.
    fn rt_json_read_enter(text: *mut u8, reader: *mut u8) -> () = enter;
}
throwing! {
    /// 1 when the innermost array or object has another entry, which comes next, and 2 when it ended.
    fn rt_json_read_more(text: *mut u8, reader: *mut u8) -> i64 = more;
}
throwing! {
    /// Reads the key of an entry.
    fn rt_json_read_key(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8 = key;
}
throwing! {
    /// Reads the key of an entry and gives its place in `names` plus 2; 1 when it is none of them. `names` has a name
    /// in each line, in which a line feed is `\n` and a backslash is `\\`.
    fn rt_json_read_place(text: *mut u8, reader: *mut u8, names: *mut u8) -> i64 = place;
}
throwing! {
    /// Goes over a value.
    fn rt_json_read_skip(text: *mut u8, reader: *mut u8) -> () = skip;
}
throwing! {
    /// Checks that nothing follows the value.
    fn rt_json_read_end(text: *mut u8, reader: *mut u8) -> () = end;
}
throwing! {
    /// Reads a value of any type and adds it to `made`, an array of `unknown` of the heap, as `rt_json_parse` does.
    fn rt_json_read_unknown(text: *mut u8, reader: *mut u8, made: *mut u8) -> () = unknown;
}
throwing! {
    /// The JSON pointers (RFC 6901) of `places`, an array of strings. Each one has the digits of how many marks were
    /// before a value, the word 0 of `reader` before it was read, and the end that goes after its pointer. The result
    /// is an array of strings.
    fn rt_json_read_paths(text: *mut u8, reader: *mut u8, places: *mut u8, region: u8) -> *mut u8 = paths;
}
throwing! {
    /// The text of the same value where each object has a key once, with the last of its values; `text` itself when no
    /// key is repeated.
    fn rt_json_read_unique(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8 = unique;
}
throwing! {
    /// 1 when the next value, a number or a string, writes a value of `decimal`, and 3 when it does not. It stays
    /// before the value.
    fn rt_json_read_is_decimal(text: *mut u8, reader: *mut u8) -> i64 = is_decimal;
}
throwing! {
    /// Reads the number or the string that `rt_json_read_is_decimal` accepted.
    pair fn rt_json_read_decimal(text: *mut u8, reader: *mut u8) -> Words = decimal;
}

/// The functions of this module.
pub(crate) fn json_read_entry_points() -> [EntryPoint; 18] {
    named![
        rt_json_read_back,
        rt_json_read_decimal,
        rt_json_read_end,
        rt_json_read_enter,
        rt_json_read_integer,
        rt_json_read_is_decimal,
        rt_json_read_key,
        rt_json_read_more,
        rt_json_read_next,
        rt_json_read_open,
        rt_json_read_paths,
        rt_json_read_place,
        rt_json_read_raw,
        rt_json_read_scalar,
        rt_json_read_skip,
        rt_json_read_text,
        rt_json_read_unique,
        rt_json_read_unknown
    ]
}
