//! The methods of `String` that compiled code calls, over the strings of the heap: every index counts
//! UTF-16 units.

use std::borrow::Cow;
use std::ops::Range;
use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::Region;
use rt_gc::object::{header, kind};
use rt_gc::{Heap, OutOfMemory};
use rt_jsnum::number::Short;
use rt_std_lang::wtf8::{decode, encode, utf16_of};

use crate::alloc::{grow, new_array};
use crate::array::Array;
use crate::byte_search::index_of_byte;
use crate::string::{FLAG_ASCII, FLAG_LONE_SURROGATES, check_byte_length, joined_pair, joins};
use crate::string_object::{
    Literal, MakeError, bytes, concat, fields, fits, from_ascii, from_pieces, from_wtf8, joined_ascii, locate, make,
};
use crate::text::{Part, fill, parts, trim, unit_matches, units};

/// An element that is a pointer.
const POINTERS: (u32, u32) = (kind::POINTER, 8);
/// An element that is a byte.
const BYTES: (u32, u32) = (kind::RAW, 1);
/// The bytes from which the string that a loop builds is in an append buffer. Measured on arm64 with appends of 10
/// bytes: up to 120 bytes a concatenation costs 13 to 23 ns, and a buffer from the start 40 to 70; from 500 bytes on
/// the buffer costs about 20 ns, and a concatenation 40 or more.
const BUILD_FROM: usize = 128;
/// U+FFFD, which takes the bytes of a lone surrogate.
const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];

static EMPTY: Literal<0> = Literal::ascii(b"");
static CHARACTERS: [Literal<1>; 128] = {
    let mut all = [const { Literal::ascii(b"\0") }; 128];
    let mut byte = 0_u8;
    while byte < 128 {
        all[byte as usize] = Literal::ascii(&[byte]);
        byte += 1;
    }
    all
};

type Made = Result<NonNull<u8>, MakeError>;

/// A string with `text`: a literal when it is empty or one ASCII character.
pub(crate) fn new_string(text: &[u8], region: Region) -> Made {
    let literal = match text {
        [] => EMPTY.object(),
        [byte @ 0..128] => CHARACTERS[usize::from(*byte)].object(),
        _ => return from_wtf8(text, region),
    };
    // SAFETY: the address of a static.
    Ok(unsafe { NonNull::new_unchecked(literal) })
}

/// A string with the text of a number.
pub(crate) fn new_number(text: &Short, region: Region) -> Result<NonNull<u8>, OutOfMemory> {
    match text.bytes() {
        [digit @ 0..128] => Ok(NonNull::from(&CHARACTERS[usize::from(*digit)]).cast()),
        digits => from_ascii(digits, region),
    }
}

/// The array of the strings with these texts.
pub(crate) fn list_of<T: AsRef<[u8]>>(texts: &[T], region: Region) -> Made {
    let count = i64::try_from(texts.len()).unwrap_or(i64::MAX);
    let list = Heap::root(new_array(kind::ARRAY, POINTERS, count, region)?);
    for text in texts {
        let string = new_string(text.as_ref(), region)?;
        // SAFETY: the array has room for a string of each text.
        unsafe { push(list.object(), string) };
    }
    Ok(list.object())
}

/// The string of one code point, a lone surrogate included.
fn of_code_point(code_point: u32, region: Region) -> Made {
    let mut text = Vec::with_capacity(4);
    encode(&mut text, code_point);
    new_string(&text, region)
}

/// `String.fromCodePoint(point)`; `None` for a value that is no code point.
pub(crate) fn from_code_point(point: i32, region: Region) -> Option<Made> {
    let point = u32::try_from(point).ok().filter(|point| *point <= u32::from(char::MAX))?;
    Some(of_code_point(point, region))
}

/// `n`, which is at most the length of a string, in 32 bits.
fn small(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A live string with its fields read.
#[derive(Clone, Copy)]
pub(crate) struct Str<'a> {
    object: NonNull<u8>,
    bytes: &'a [u8],
    units: u32,
    flags: u32,
}

/// The matches of a search, in bytes or, in a text with lone surrogates, in units.
struct Matches {
    in_units: bool,
    /// The length of the text searched for.
    length: usize,
    starts: Vec<usize>,
}

impl<'a> Str<'a> {
    /// The string at `object`.
    ///
    /// # Safety
    ///
    /// `object` is a live string, and it stays alive while the result is used.
    pub(crate) unsafe fn new(object: NonNull<u8>) -> Self {
        // SAFETY: the caller's contract.
        let (bytes, fields) = unsafe { (bytes(object), fields(object)) };
        Self { object, bytes, units: fields.utf16_length, flags: fields.flags }
    }

    /// Its WTF-8 bytes.
    pub(crate) const fn bytes(self) -> &'a [u8] {
        self.bytes
    }

    /// The value of `length`.
    pub(crate) const fn length(self) -> u32 {
        self.units
    }

    pub(crate) const fn is_ascii(self) -> bool {
        self.flags & FLAG_ASCII != 0
    }

    /// `s.isWellFormed()`.
    pub(crate) const fn is_well_formed(self) -> bool {
        self.flags & FLAG_LONE_SURROGATES == 0
    }

    /// The text, when it has no lone surrogate.
    pub(crate) fn utf8(self) -> Option<&'a str> {
        // SAFETY: WTF-8 without lone surrogates is UTF-8, and the flag says whether there is one.
        self.is_well_formed().then(|| unsafe { std::str::from_utf8_unchecked(self.bytes) })
    }

    /// `index` between 0 and the length.
    fn clamp(self, index: i64) -> u32 {
        u32::try_from(index.max(0)).map_or(self.units, |index| index.min(self.units))
    }

    /// The byte offset of the code point that holds the unit at `at`, and whether `at` is the second half of a pair.
    /// The end is after the last one.
    pub(crate) fn place(self, at: u32) -> (usize, bool) {
        if at >= self.units {
            return (self.bytes.len(), false);
        }
        if self.is_ascii() {
            return (at as usize, false);
        }
        // SAFETY: a live string and a unit of it.
        let entry = unsafe { locate(self.object, at) };
        (entry.offset as usize, entry.position != at)
    }

    /// The text of the units `from..to`; a cut pair leaves its half as a lone surrogate.
    fn cut(self, from: u32, to: u32) -> Cow<'a, [u8]> {
        if from >= to {
            return Cow::Borrowed(&[]);
        }
        let ((mut start, second), (end, cut)) = (self.place(from), self.place(to));
        if !second && !cut {
            return Cow::Borrowed(&self.bytes[start..end]);
        }
        let mut text = Vec::new();
        if second {
            let (code_point, width) = decode(self.bytes, start);
            encode(&mut text, u32::from(utf16_of(code_point)[1]));
            start += width;
        }
        text.extend_from_slice(&self.bytes[start..end]);
        if cut {
            encode(&mut text, u32::from(utf16_of(decode(self.bytes, end).0)[0]));
        }
        Cow::Owned(text)
    }

    /// The string with `text`, a part of this one: this one when it is all of it.
    fn part(self, text: &[u8], region: Region) -> Made {
        // SAFETY: a live string.
        if text.len() == self.bytes.len() && unsafe { fits(self.object, region) } {
            return Ok(self.object);
        }
        new_string(text, region)
    }

    /// The byte offset after the code point at `offset`; `None` at the end.
    pub(crate) fn next(self, offset: usize) -> Option<usize> {
        (offset < self.bytes.len()).then(|| offset + decode(self.bytes, offset).1)
    }

    /// The string of the code point at the byte `offset`.
    pub(crate) fn symbol(self, offset: usize, region: Region) -> Made {
        self.part(&self.bytes[offset..self.next(offset).unwrap_or(offset)], region)
    }

    /// The code point that holds the unit at `index`, and whether `index` is its second half.
    fn at(self, index: i64) -> Option<(u32, bool)> {
        let index = u32::try_from(index).ok().filter(|index| *index < self.units)?;
        let (offset, second) = self.place(index);
        Some((decode(self.bytes, offset).0, second))
    }

    /// The unit at `index`.
    pub(crate) fn unit(self, index: i64) -> Option<u16> {
        self.at(index).map(|(code_point, second)| utf16_of(code_point)[usize::from(second)])
    }

    /// `s.charAt(index)`.
    pub(crate) fn char_at(self, index: i64, region: Region) -> Made {
        self.unit(index).map_or_else(|| new_string(&[], region), |unit| of_code_point(u32::from(unit), region))
    }

    /// `s.codePointAt(index)`.
    pub(crate) fn code_point_at(self, index: i64) -> Option<u32> {
        self.at(index).map(|(point, second)| if second { u32::from(utf16_of(point)[1]) } else { point })
    }

    /// `s.slice(start, end)`.
    pub(crate) fn slice(self, start: i64, end: i64, region: Region) -> Made {
        let from_end = |index: i64| if index < 0 { index + i64::from(self.units) } else { index };
        self.part(&self.cut(self.clamp(from_end(start)), self.clamp(from_end(end))), region)
    }

    /// `s.substring(start, end)`.
    pub(crate) fn substring(self, start: i64, end: i64, region: Region) -> Made {
        let (start, end) = (self.clamp(start), self.clamp(end));
        self.part(&self.cut(start.min(end), start.max(end)), region)
    }

    /// `s.indexOf(search, from)`.
    pub(crate) fn index_of(self, search: Self, from: i64) -> Option<usize> {
        let from = self.clamp(from);
        if search.units == 0 {
            return Some(from as usize);
        }
        let (Some(text), Some(search_text)) = (self.utf8(), search.utf8()) else {
            return unit_matches(self.bytes, search.bytes).find(|start| *start >= from as usize);
        };
        let (offset, second) = self.place(from);
        // No match starts in the middle of a pair, which takes 4 bytes.
        let (start, position) = if second { (offset + 4, from + 1) } else { (offset, from) };
        // A single byte needs no table of the needle.
        let found = match search.bytes {
            [byte] => index_of_byte(&self.bytes[start..], *byte),
            _ => text[start..].find(search_text),
        }?;
        Some(position as usize + if self.is_ascii() { found } else { units(&self.bytes[start..start + found]) })
    }

    /// `s.lastIndexOf(search, from)`.
    pub(crate) fn last_index_of(self, search: Self, from: i64) -> Option<usize> {
        let last = self.clamp(from).min(self.units.checked_sub(search.units)?);
        if search.units == 0 {
            return Some(last as usize);
        }
        let (Some(text), Some(search_text)) = (self.utf8(), search.utf8()) else {
            return unit_matches(self.bytes, search.bytes).take_while(|start| *start <= last as usize).last();
        };
        // A match that starts at `last` or before ends here at the latest.
        let end = text.floor_char_boundary(self.place(last).0 + search_text.len());
        text[..end].rfind(search_text).map(|found| units(&self.bytes[..found]))
    }

    /// Whether the units from `at` on start with those of `search`.
    fn has_at(self, search: Self, at: u32) -> bool {
        let end = at.checked_add(search.units).filter(|end| *end <= self.units);
        end.is_some_and(|end| *self.cut(at, end) == *search.bytes)
    }

    /// `s.startsWith(search, position)`.
    pub(crate) fn starts_with(self, search: Self, position: i64) -> bool {
        self.has_at(search, self.clamp(position))
    }

    /// `s.endsWith(search, end)`.
    pub(crate) fn ends_with(self, search: Self, end: i64) -> bool {
        self.clamp(end).checked_sub(search.units).is_some_and(|start| self.has_at(search, start))
    }

    /// `s.repeat(count)`.
    pub(crate) fn repeat(self, count: u64, region: Region) -> Made {
        if self.bytes.is_empty() || count == 0 {
            return new_string(&[], region);
        }
        if count == 1 {
            return self.part(self.bytes, region);
        }
        let length = check_byte_length((self.bytes.len() as u64).saturating_mul(count))?;
        // Under the length, which is of 32 bits.
        let count = length / small(self.bytes.len());
        if joins(self.bytes, self.bytes) {
            return from_pieces(std::iter::repeat_n(self.bytes, count as usize), region);
        }
        let flags = self.flags & (FLAG_ASCII | FLAG_LONE_SURROGATES);
        Ok(make(length, (count * self.units, flags), region, |out| fill(out, self.bytes))?)
    }

    /// `s.padStart(length, filler)`, or `s.padEnd(length, filler)` with `at_end`.
    pub(crate) fn pad(self, length: i64, filler: Self, at_end: bool, region: Region) -> Made {
        let missing = u64::try_from(length.saturating_sub(i64::from(self.units))).unwrap_or(0);
        if missing == 0 || filler.units == 0 {
            return self.part(self.bytes, region);
        }
        let rest = missing % u64::from(filler.units);
        let rest = filler.cut(0, u32::try_from(rest).unwrap_or(0));
        // The whole fillers are a string of their own, so that a long padding is made by doubling in the heap.
        let padding = Heap::root(filler.repeat(missing / u64::from(filler.units), region)?);
        // SAFETY: a string just made, which the handle keeps alive.
        let whole = unsafe { bytes(padding.object()) };
        let pieces = if at_end { [self.bytes, whole, &rest] } else { [whole, &rest, self.bytes] };
        from_pieces(pieces.into_iter(), region)
    }

    /// `s.trim()` and its halves.
    pub(crate) fn trim(self, sides: u32, region: Region) -> Made {
        self.part(trim(self.bytes, sides), region)
    }

    /// The matches of `search` that do not overlap, the first `limit` ones.
    fn matches(self, search: Self, limit: usize) -> Matches {
        if search.units == 0 {
            let starts = (0..=self.units as usize).take(limit).collect();
            return Matches { in_units: true, length: 0, starts };
        }
        if let (Some(text), Some(search_text)) = (self.utf8(), search.utf8()) {
            let starts = if let [byte] = search.bytes {
                let places = self.bytes.iter().enumerate().filter(|(_, other)| *other == byte);
                places.take(limit).map(|(start, _)| start).collect()
            } else {
                text.match_indices(search_text).take(limit).map(|(start, _)| start).collect()
            };
            return Matches { in_units: false, length: search_text.len(), starts };
        }
        let length = search.units as usize;
        let mut free = 0;
        let starts = unit_matches(self.bytes, search.bytes).filter(|start| {
            let apart = *start >= free;
            if apart {
                free = start + length;
            }
            apart
        });
        Matches { in_units: true, length, starts: starts.take(limit).collect() }
    }

    /// The text between two places of `matches`.
    fn between(self, matches: &Matches, range: Range<usize>) -> Cow<'a, [u8]> {
        if matches.in_units {
            self.cut(small(range.start), small(range.end))
        } else {
            Cow::Borrowed(&self.bytes[range])
        }
    }

    /// The end of the string as `matches` counts.
    const fn end(self, matches: &Matches) -> usize {
        if matches.in_units { self.units as usize } else { self.bytes.len() }
    }

    /// `s.replace(search, replacement)`, or `s.replaceAll(search, replacement)` with `all`.
    pub(crate) fn replace(self, search: Self, replacement: Self, all: bool, region: Region) -> Made {
        let matches = self.matches(search, if all { usize::MAX } else { 1 });
        if matches.starts.is_empty() {
            return self.part(self.bytes, region);
        }
        let parts = parts(replacement.bytes);
        let end = self.end(&matches);
        let mut pieces = Vec::new();
        let mut done = 0;
        for start in &matches.starts {
            pieces.push(self.between(&matches, done..*start));
            done = start + matches.length;
            pieces.extend(parts.iter().map(|part| match part {
                Part::Text(text) => Cow::Borrowed(*text),
                Part::Match => Cow::Borrowed(search.bytes),
                Part::Before => self.between(&matches, 0..*start),
                Part::After => self.between(&matches, done..end),
            }));
        }
        pieces.push(self.between(&matches, done..end));
        from_pieces(pieces.iter().map(|piece| &**piece), region)
    }

    /// `s.split(separator, limit)`; a negative limit is none.
    pub(crate) fn split(self, separator: Self, limit: i64, region: Region) -> Made {
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        let mut matches = self.matches(separator, limit.saturating_add(1));
        let by_unit = separator.units == 0;
        if by_unit {
            // Between two units, and not at the ends.
            matches.starts.retain(|start| (1..self.units as usize).contains(start));
        }
        let count = if by_unit && self.units == 0 { 0 } else { limit.min(matches.starts.len() + 1) };
        let mut done = 0;
        let ends = matches.starts.iter().copied().chain([self.end(&matches)]).take(count);
        let parts = ends.map(|start| {
            let part = self.between(&matches, done..start);
            done = start + matches.length;
            part
        });
        list_of(&parts.collect::<Vec<_>>(), region)
    }

    /// `s.toLowerCase()`, or `s.toUpperCase()` with `upper`.
    pub(crate) fn to_case(self, upper: bool, region: Region) -> Made {
        if self.is_ascii() {
            let changes = |byte: &u8| if upper { byte.is_ascii_lowercase() } else { byte.is_ascii_uppercase() };
            if !self.bytes.iter().any(changes) {
                return self.part(self.bytes, region);
            }
            return Ok(make(small(self.bytes.len()), (self.units, FLAG_ASCII), region, |out| {
                out.copy_from_slice(self.bytes);
                if upper { out.make_ascii_uppercase() } else { out.make_ascii_lowercase() }
            })?);
        }
        // A lone surrogate has no case and ends a word, as the end of the text does.
        let mut text = Vec::with_capacity(self.bytes.len());
        for chunk in self.bytes.utf8_chunks() {
            let mapped = if upper { chunk.valid().to_uppercase() } else { chunk.valid().to_lowercase() };
            text.extend_from_slice(mapped.as_bytes());
            text.extend_from_slice(chunk.invalid());
        }
        new_string(&text, region)
    }

    /// `s.toWellFormed()`.
    pub(crate) fn to_well_formed(self, region: Region) -> Made {
        if self.is_well_formed() {
            return self.part(self.bytes, region);
        }
        Ok(make(small(self.bytes.len()), (self.units, 0), region, |out| {
            out.copy_from_slice(self.bytes);
            for at in 0..out.len() - 2 {
                // Only a lone surrogate has a second byte over 0x9F after 0xED.
                if out[at] == 0xED && out[at + 1] > 0x9F {
                    out[at..at + 3].copy_from_slice(&REPLACEMENT);
                }
            }
        })?)
    }
}

/// Adds a string to an array of strings.
///
/// # Safety
///
/// `array` is a live array of pointers with room for one more, and `string` lives as long as it.
unsafe fn push(array: NonNull<u8>, string: NonNull<u8>) {
    let fields = array.cast::<Array>().as_ptr();
    // SAFETY: the caller's contract; the barrier finds no arena pointer in the heap, because of the lives of the two.
    unsafe {
        let at = usize::try_from((*fields).length).unwrap_or(0);
        let slot = (*fields).elements.cast::<std::ffi::c_void>().cast::<*mut u8>().add(at);
        let _ = write_barrier(array, slot.cast_const().cast(), string.as_ptr());
        slot.write(string.as_ptr());
        (*fields).length += 1;
    }
}

/// The strings of an array.
///
/// # Safety
///
/// `array` is an array of strings that stays as it is during `'a`.
pub(crate) unsafe fn strings_of<'a>(array: NonNull<u8>) -> &'a [NonNull<u8>] {
    // SAFETY: the caller's contract; an array without elements may have no buffer.
    unsafe {
        let array = array.cast::<Array>().as_ref();
        let length = usize::try_from(array.length).unwrap_or(0);
        let first = NonNull::new(array.elements.cast::<std::ffi::c_void>().cast::<NonNull<u8>>());
        std::slice::from_raw_parts(first.unwrap_or(NonNull::dangling()).as_ptr(), length)
    }
}

/// `array.join(separator)`.
///
/// # Safety
///
/// `array` is a live array of strings and `separator` a live string.
pub(crate) unsafe fn join(array: NonNull<u8>, separator: NonNull<u8>, region: Region) -> Made {
    // SAFETY: the caller's contract.
    let strings = unsafe { strings_of(array) };
    if let [only] = strings {
        // SAFETY: a string of the array.
        let only = unsafe { Str::new(*only) };
        return only.part(only.bytes, region);
    }
    // SAFETY: the caller's contract, and the strings of the array are live.
    if let Some(joined) = unsafe { joined_ascii(strings, separator, region) } {
        return joined;
    }
    // SAFETY: the caller's contract.
    let separator = unsafe { bytes(separator) };
    let pieces = strings.iter().enumerate().flat_map(|(at, string)| {
        // SAFETY: as above.
        [if at == 0 { &[][..] } else { separator }, unsafe { bytes(*string) }]
    });
    from_pieces(pieces, region)
}

/// `held` and `string`, one after the other. `held` is what a loop has built: a string while it is short, and then an
/// append buffer, which is the result too.
///
/// # Errors
///
/// As [`append`]; `held` is as before.
///
/// # Safety
///
/// `held` is a live string, or a live buffer that this function made, and `string` a live string.
pub(crate) unsafe fn build(held: NonNull<u8>, string: NonNull<u8>, region: Region) -> Made {
    // SAFETY: the caller's contract. The handle keeps the new buffer, which nothing else has yet.
    unsafe {
        if header(held).type_id() != kind::STRING {
            append(held, string)?;
            return Ok(held);
        }
        let length = bytes(held).len() + bytes(string).len();
        if length < BUILD_FROM {
            return concat(held, string, region);
        }
        // Room to grow for a while. Only the length has the limit of a string.
        let capacity = 2 * i64::from(check_byte_length(length as u64)?);
        let buffer = Heap::root(new_array(kind::ARRAY, BYTES, capacity, region)?);
        append(buffer.object(), held)?;
        append(buffer.object(), string)?;
        Ok(buffer.object())
    }
}

/// The string of what a loop has built, `held`, as [`build`] gave it.
///
/// # Safety
///
/// As in [`build`].
pub(crate) unsafe fn built(held: NonNull<u8>, region: Region) -> Made {
    // SAFETY: the caller's contract.
    unsafe { if header(held).type_id() == kind::STRING { Ok(held) } else { finish(held, region) } }
}

/// An empty append buffer.
pub(crate) fn new_buffer(region: Region) -> Result<NonNull<u8>, OutOfMemory> {
    new_array(kind::ARRAY, BYTES, 0, region)
}

/// The text of an append buffer.
///
/// # Safety
///
/// `buffer` is a live append buffer, and nothing writes it while the result is used.
pub(crate) unsafe fn buffer_text<'a>(buffer: NonNull<u8>) -> &'a [u8] {
    // SAFETY: the caller's contract; a buffer without text may have no elements.
    unsafe {
        let array = buffer.cast::<Array>().as_ref();
        let first = NonNull::new(array.elements).unwrap_or(NonNull::dangling());
        std::slice::from_raw_parts(first.as_ptr(), usize::try_from(array.length).unwrap_or(0))
    }
}

/// Adds `string` to an append buffer.
///
/// # Errors
///
/// [`MakeError::Text`] past the longest string, [`MakeError::Memory`] without memory; the buffer is as before.
///
/// # Safety
///
/// `buffer` is a live append buffer and `string` a live string.
pub(crate) unsafe fn append(buffer: NonNull<u8>, string: NonNull<u8>) -> Result<(), MakeError> {
    // SAFETY: the caller's contract.
    unsafe { append_bytes(buffer, bytes(string)) }
}

/// Adds `more`, WTF-8, to an append buffer.
///
/// # Errors
///
/// As [`append`].
///
/// # Safety
///
/// `buffer` is a live append buffer.
pub(crate) unsafe fn append_bytes(buffer: NonNull<u8>, more: &[u8]) -> Result<(), MakeError> {
    // SAFETY: the caller's contract. The text of the buffer is not used after the write.
    unsafe {
        let before = buffer_text(buffer);
        if more.is_empty() {
            return Ok(());
        }
        // A pair takes the place of the lead before it and of the trail after it.
        let pair = joined_pair(before, more);
        let (kept, rest) = if pair.is_some() { (before.len() - 3, &more[3..]) } else { (before.len(), more) };
        let pair = pair.as_ref().map_or(&[][..], |pair| &pair[..]);
        let length = check_byte_length((kept + pair.len() + rest.len()) as u64)?;
        grow(buffer, BYTES, i64::from(length))?;
        let array = buffer.cast::<Array>().as_ptr();
        let end = (*array).elements.add(kept);
        end.copy_from_nonoverlapping(pair.as_ptr(), pair.len());
        end.add(pair.len()).copy_from_nonoverlapping(rest.as_ptr(), rest.len());
        (*array).length = i64::from(length);
    }
    Ok(())
}

/// The string with the text of an append buffer.
///
/// # Safety
///
/// `buffer` is a live append buffer.
pub(crate) unsafe fn finish(buffer: NonNull<u8>, region: Region) -> Made {
    // SAFETY: the caller's contract; the caller's frame keeps the buffer alive.
    new_string(unsafe { buffer_text(buffer) }, region)
}
