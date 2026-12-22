//! Strings as objects of the heap, of an arena or of read-only memory (004, `contracts/string-representation.md`): the
//! fields of the contract and the bytes after them. The rules of the text are those of [`string`](crate::string).

use std::cmp::Ordering;
use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::{Header, Region};
use rt_gc::object::{header, kind};
use rt_gc::{Heap, OutOfMemory};

use crate::alloc::allocate;
use crate::string::{
    FLAG_ASCII, FLAG_INDEX_BUILT, FLAG_LONE_SURROGATES, INDEX_STRIDE, IndexEntry, JsString, StringError, append,
    build_index, check_byte_length, compare_bytes, hash_bytes, joins, locate_from, measure,
};

/// The offset of the bytes in a string.
pub const BYTES_OFFSET: usize = size_of::<StringObject>();
/// The offset of the entries in the object of a UTF-16 index.
const ENTRIES_OFFSET: usize = size_of::<Header>();

/// The fields of a string; its bytes follow them.
#[derive(Debug)]
#[repr(C)]
pub struct StringObject {
    /// The header, of kind [`STRING`](kind::STRING).
    pub header: Header,
    /// The bytes of the WTF-8 text.
    pub byte_length: u32,
    /// The value of `length`.
    pub utf16_length: u32,
    /// The flags of [`string`](crate::string).
    pub flags: u32,
    /// The hash of the bytes, or 0 while nobody asked for it.
    pub hash: u32,
    /// The object with the entries of the UTF-16 index from its byte 8 on, or null.
    pub index: *mut u8,
}

/// An ASCII string in read-only memory, as the compiler writes the literals.
#[derive(Debug)]
#[repr(C, align(16))]
pub struct Literal<const N: usize> {
    fields: StringObject,
    bytes: [u8; N],
}

// SAFETY: immortal: nobody writes a literal, and its only pointer is null, so every core may read it.
unsafe impl<const N: usize> Sync for Literal<N> {}

impl<const N: usize> Literal<N> {
    /// The literal of `bytes`.
    ///
    /// # Panics
    ///
    /// When a byte is not ASCII; for a constant, that is an error of the build.
    #[must_use]
    pub const fn ascii(bytes: &[u8; N]) -> Self {
        assert!(bytes.is_ascii());
        // `N` as 32 bits: neither `try_from` nor a cast is allowed here, and literals are short.
        let mut length = 0_u32;
        while (length as usize) < N {
            length += 1;
        }
        let fields = StringObject {
            header: Header::immortal(kind::STRING),
            byte_length: length,
            utf16_length: length,
            flags: FLAG_ASCII,
            hash: hash_bytes(bytes),
            index: std::ptr::null_mut(),
        };
        Self { fields, bytes: *bytes }
    }

    /// Its address, as a value of type `string`.
    #[must_use]
    pub const fn object(&'static self) -> *mut u8 {
        std::ptr::from_ref(self).cast::<u8>().cast_mut()
    }
}

/// The fields of a string.
///
/// # Safety
///
/// `string` is a live string, and nothing writes its fields while the result is used.
pub(crate) unsafe fn fields<'a>(string: NonNull<u8>) -> &'a StringObject {
    // SAFETY: the caller's contract; a string starts with its fields.
    unsafe { string.cast::<StringObject>().as_ref() }
}

/// The WTF-8 bytes of a string.
///
/// # Safety
///
/// `string` is a live string and stays alive while the result is used.
#[must_use]
pub unsafe fn bytes<'a>(string: NonNull<u8>) -> &'a [u8] {
    // SAFETY: the caller's contract: the bytes follow the fields and never change.
    unsafe {
        let length = fields(string).byte_length as usize;
        std::slice::from_raw_parts(string.as_ptr().add(BYTES_OFFSET), length)
    }
}

/// A new string of `length` bytes, which `fill` writes.
fn make(
    length: u32,
    (utf16_length, flags): (u32, u32),
    region: Region,
    fill: impl FnOnce(&mut [u8]),
) -> Result<NonNull<u8>, OutOfMemory> {
    let string = allocate(kind::STRING, BYTES_OFFSET + length as usize, region)?;
    // SAFETY: a new object with room for the fields and `length` bytes, which are zero, and nothing else refers to it.
    unsafe {
        let object = string.cast::<StringObject>().as_ptr();
        (*object).byte_length = length;
        (*object).utf16_length = utf16_length;
        (*object).flags = flags;
        fill(std::slice::from_raw_parts_mut(string.as_ptr().add(BYTES_OFFSET), length as usize));
    }
    Ok(string)
}

/// Why a string was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MakeError {
    /// The text cannot be a string.
    Text(StringError),
    /// There is no memory for it.
    Memory(OutOfMemory),
}

impl From<StringError> for MakeError {
    fn from(error: StringError) -> Self {
        Self::Text(error)
    }
}

impl From<OutOfMemory> for MakeError {
    fn from(error: OutOfMemory) -> Self {
        Self::Memory(error)
    }
}

/// A string with the WTF-8 `text`.
fn from_wtf8(text: &[u8], region: Region) -> Result<NonNull<u8>, MakeError> {
    let length = check_byte_length(text.len() as u64)?;
    Ok(make(length, measure(text), region, |bytes| bytes.copy_from_slice(text))?)
}

/// A string with `text`, which is UTF-8 or it is an error.
///
/// # Errors
///
/// [`MakeError::Text`] for bytes that are not UTF-8 or too many of them, [`MakeError::Memory`] without memory.
pub fn from_utf8(text: &[u8], region: Region) -> Result<NonNull<u8>, MakeError> {
    std::str::from_utf8(text).map_err(|error| StringError::InvalidUtf8 { valid_up_to: error.valid_up_to() })?;
    from_wtf8(text, region)
}

/// A string with these UTF-16 units.
///
/// # Errors
///
/// As for [`from_utf8`].
pub fn from_units(units: &[u16], region: Region) -> Result<NonNull<u8>, MakeError> {
    from_wtf8(JsString::from_utf16(units)?.as_wtf8(), region)
}

/// A string of the heap with a short text of the runtime.
///
/// # Errors
///
/// [`OutOfMemory`] when the heap has no room.
pub(crate) fn from_str(text: &str) -> Result<NonNull<u8>, OutOfMemory> {
    let length = u32::try_from(text.len()).map_err(|_| OutOfMemory { size: text.len() })?;
    make(length, measure(text.as_bytes()), Region::Heap, |bytes| bytes.copy_from_slice(text.as_bytes()))
}

/// Whether an operation that makes strings in `region` may give `string` itself: a string of an arena belongs to the
/// current one or to one around it, so it is only missing in the heap.
///
/// # Safety
///
/// `string` is a live string.
unsafe fn fits(string: NonNull<u8>, region: Region) -> bool {
    // SAFETY: the caller's contract.
    region == Region::Arena || unsafe { header(string) }.region() != Region::Arena
}

/// `a + b`.
///
/// # Errors
///
/// [`MakeError::Text`] past the longest string, [`MakeError::Memory`] without memory.
///
/// # Safety
///
/// `a` and `b` are live strings.
pub unsafe fn concat(a: NonNull<u8>, b: NonNull<u8>, region: Region) -> Result<NonNull<u8>, MakeError> {
    // SAFETY: the caller's contract. The strings stay alive in the caller's frame, and nothing writes them.
    unsafe {
        let (left, right) = (bytes(a), bytes(b));
        for (string, other) in [(a, right), (b, left)] {
            if other.is_empty() && fits(string, region) {
                return Ok(string);
            }
        }
        let length = check_byte_length(left.len() as u64 + right.len() as u64)?;
        if joins(left, right) {
            let mut joined = left.to_vec();
            append(&mut joined, right);
            return from_wtf8(&joined, region);
        }
        let (first, second) = (fields(a), fields(b));
        let flags = (first.flags & second.flags & FLAG_ASCII) | ((first.flags | second.flags) & FLAG_LONE_SURROGATES);
        Ok(make(length, (first.utf16_length + second.utf16_length, flags), region, |bytes| {
            let (start, end) = bytes.split_at_mut(left.len());
            start.copy_from_slice(left);
            end.copy_from_slice(right);
        })?)
    }
}

/// The order of `<` on strings.
///
/// # Safety
///
/// `a` and `b` are live strings.
#[must_use]
pub unsafe fn compare(a: NonNull<u8>, b: NonNull<u8>) -> Ordering {
    // SAFETY: the caller's contract.
    unsafe { compare_bytes(bytes(a), bytes(b)) }
}

/// The byte offset of the code point that holds the UTF-16 unit at `at`, the byte length for the end, or `None` outside
/// the string. The first call on a long string that is not ASCII builds its index.
///
/// # Safety
///
/// `string` is a live string.
#[must_use]
pub unsafe fn byte_offset(string: NonNull<u8>, at: i64) -> Option<u32> {
    // SAFETY: the caller's contract.
    let (length, units, flags) = unsafe {
        let fields = fields(string);
        (fields.byte_length, fields.utf16_length, fields.flags)
    };
    let at = u32::try_from(at).ok().filter(|at| *at <= units)?;
    if at == units {
        return Some(length);
    }
    if flags & FLAG_ASCII != 0 {
        return Some(at);
    }
    // SAFETY: the caller's contract; an index has an entry for each multiple of the stride under the length.
    unsafe {
        let entry = match NonNull::new(index_of(string)) {
            Some(index) => index.byte_add(ENTRIES_OFFSET).cast::<IndexEntry>().add((at / INDEX_STRIDE) as usize).read(),
            None => IndexEntry::START,
        };
        Some(locate_from(bytes(string), entry, at).offset)
    }
}

/// The index of a string, built now when it is worth it; null when there is none: the string is short or read-only, or
/// the heap has no room for the index.
///
/// # Safety
///
/// `string` is a live string.
unsafe fn index_of(string: NonNull<u8>) -> *mut u8 {
    // SAFETY: the caller's contract.
    let (built, units) = unsafe { (fields(string).index, fields(string).utf16_length) };
    // SAFETY: as above.
    let read_only = unsafe { header(string) }.region() == Region::ReadOnly;
    if !built.is_null() || read_only || units <= INDEX_STRIDE {
        return built;
    }
    // SAFETY: as above.
    let entries = build_index(unsafe { bytes(string) });
    // The index is in the heap also for a string of an arena: the string may belong to an arena around the current one,
    // which would end before it.
    let Ok(index) = Heap::try_alloc(kind::RAW, ENTRIES_OFFSET + size_of_val(&*entries)) else { return built };
    // SAFETY: a new object with room for the entries, and a live string that is not read-only. Both are in the heap, or
    // the string is in an arena, so the barrier finds no arena pointer.
    unsafe {
        let first = index.byte_add(ENTRIES_OFFSET).cast::<IndexEntry>();
        first.copy_from_nonoverlapping(NonNull::from(&*entries).cast(), entries.len());
        let object = string.cast::<StringObject>().as_ptr();
        let _ = write_barrier(string, (&raw const (*object).index).cast(), index.as_ptr());
        (*object).index = index.as_ptr();
        (*object).flags |= FLAG_INDEX_BUILT;
    }
    index.as_ptr()
}
