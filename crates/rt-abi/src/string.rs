//! Strings as 004 defines them (FR-011 to FR-014, `contracts/string-representation.md`): immutable WTF-8 bytes with
//! the byte length, the UTF-16 length, the flags, a hash computed on first use and, for non-ASCII strings, an index
//! built on the first indexed read. The functions `rt_string_*` of 010 wrap these on the collector's heap.
//!
//! WTF-8 is UTF-8 that also holds a lone surrogate, as the 3-byte sequence `ED A0..BF xx` UTF-8 forbids; a surrogate
//! pair is always its 4-byte code point, so equal strings have equal bytes.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell};
use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// Flag: every byte is ASCII, so the byte offset of a UTF-16 index is the index.
pub const FLAG_ASCII: u32 = 1;
/// Flag: the string holds at least one lone surrogate.
pub const FLAG_LONE_SURROGATES: u32 = 1 << 1;
/// Flag: the string is the interned copy of its value.
pub const FLAG_INTERNED: u32 = 1 << 2;
/// Flag: the UTF-16 index is built.
pub const FLAG_INDEX_BUILT: u32 = 1 << 3;
/// Code units between two entries of the UTF-16 index.
pub const INDEX_STRIDE: u32 = 64;
/// The longest string, in bytes: lengths are 32-bit.
pub const MAX_BYTE_LENGTH: u64 = (1 << 32) - 1;
/// The `code` of the `RangeError` for a string over [`MAX_BYTE_LENGTH`] bytes (005).
pub const ERR_STRING_TOO_LONG: &str = "ERR_STRING_TOO_LONG";
/// The `code` of the `TypeError` for bytes that are not UTF-8 (005).
pub const ERR_ENCODING_INVALID_DATA: &str = "ERR_ENCODING_INVALID_DATA";

/// The first surrogate and the first trail surrogate.
const LEADS: u32 = 0xD800;
const TRAILS: u32 = 0xDC00;
/// The first code point past the surrogates, and the first one that takes two UTF-16 units.
const AFTER_SURROGATES: u32 = 0xE000;
const SUPPLEMENTARY: u32 = 0x1_0000;
const REPLACEMENT: char = '\u{FFFD}';
/// FNV-1a, 32 bits.
const FNV_OFFSET: u32 = 0x811C_9DC5;
const FNV_PRIME: u32 = 0x0100_0193;

/// Why a string could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StringError {
    /// It would be longer than [`MAX_BYTE_LENGTH`] bytes: `RangeError` `ERR_STRING_TOO_LONG`.
    TooLong {
        /// The bytes it would have, or `u64::MAX` past that.
        bytes: u64,
    },
    /// The bytes are not UTF-8: `TypeError` `ERR_ENCODING_INVALID_DATA`.
    InvalidUtf8 {
        /// The length of the valid UTF-8 before the first wrong byte.
        valid_up_to: usize,
    },
}

impl StringError {
    /// The error's `code` (005).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::TooLong { .. } => ERR_STRING_TOO_LONG,
            Self::InvalidUtf8 { .. } => ERR_ENCODING_INVALID_DATA,
        }
    }
}

impl fmt::Display for StringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { bytes } => {
                write!(f, "{}: a string of {bytes} bytes is longer than {MAX_BYTE_LENGTH}", self.code())
            }
            Self::InvalidUtf8 { valid_up_to } => write!(f, "{}: invalid UTF-8 at byte {valid_up_to}", self.code()),
        }
    }
}

impl std::error::Error for StringError {}

/// `bytes` as a string length, or `ERR_STRING_TOO_LONG` past [`MAX_BYTE_LENGTH`].
///
/// # Errors
///
/// [`StringError::TooLong`] when `bytes` is over [`MAX_BYTE_LENGTH`].
pub fn check_byte_length(bytes: u64) -> Result<u32, StringError> {
    u32::try_from(bytes).map_err(|_| StringError::TooLong { bytes })
}

/// One entry of the UTF-16 index: the code point that holds the unit at a multiple of [`INDEX_STRIDE`].
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub(crate) struct IndexEntry {
    /// Its byte offset.
    pub(crate) offset: u32,
    /// The UTF-16 position of its first unit: the mark, or one before it when the mark is the second half of a pair.
    pub(crate) position: u32,
}

impl IndexEntry {
    /// The first code point of a string.
    pub(crate) const START: Self = Self { offset: 0, position: 0 };
}

/// An immutable string.
pub struct JsString {
    bytes: Box<[u8]>,
    utf16_len: u32,
    flags: Cell<u32>,
    /// 0 until computed.
    hash: Cell<u32>,
    index: OnceCell<Box<[IndexEntry]>>,
}

impl JsString {
    /// Takes WTF-8 bytes this module wrote, counting their UTF-16 units and setting their flags.
    fn from_wtf8(bytes: Vec<u8>) -> Result<Self, StringError> {
        check_byte_length(bytes.len() as u64)?;
        let (units, flags) = measure(&bytes);
        Ok(Self {
            bytes: bytes.into(),
            utf16_len: units,
            flags: Cell::new(flags),
            hash: Cell::new(0),
            index: OnceCell::new(),
        })
    }

    /// A string from UTF-8 bytes (`rt_string_from_utf8`).
    ///
    /// # Errors
    ///
    /// [`StringError::InvalidUtf8`] when `bytes` is not UTF-8; [`StringError::TooLong`] past [`MAX_BYTE_LENGTH`].
    pub fn from_utf8(bytes: &[u8]) -> Result<Self, StringError> {
        let text = std::str::from_utf8(bytes).map_err(|e| StringError::InvalidUtf8 { valid_up_to: e.valid_up_to() })?;
        Self::from_wtf8(text.as_bytes().to_vec())
    }

    /// A string from bytes read as UTF-8 with U+FFFD in place of each wrong sequence.
    ///
    /// # Errors
    ///
    /// [`StringError::TooLong`] past [`MAX_BYTE_LENGTH`].
    pub fn from_utf8_lossy(bytes: &[u8]) -> Result<Self, StringError> {
        Self::from_wtf8(String::from_utf8_lossy(bytes).into_owned().into_bytes())
    }

    /// A string from UTF-16 units: each pair becomes its code point, each lone surrogate its 3-byte sequence.
    ///
    /// # Errors
    ///
    /// [`StringError::TooLong`] past [`MAX_BYTE_LENGTH`].
    pub fn from_utf16(units: &[u16]) -> Result<Self, StringError> {
        let mut bytes = Vec::with_capacity(units.len());
        for unit in char::decode_utf16(units.iter().copied()) {
            encode(&mut bytes, unit.map_or_else(|lone| u32::from(lone.unpaired_surrogate()), u32::from));
        }
        Self::from_wtf8(bytes)
    }

    /// `self + other`. A lone lead surrogate at the end of `self` and a lone trail surrogate at the start of `other`
    /// become one code point, as the same units are in UTF-16.
    ///
    /// # Errors
    ///
    /// [`StringError::TooLong`] past [`MAX_BYTE_LENGTH`], checked before copying.
    pub fn concat(&self, other: &Self) -> Result<Self, StringError> {
        check_byte_length(u64::from(self.byte_len()) + u64::from(other.byte_len()))?;
        let mut bytes = Vec::with_capacity(self.bytes.len() + other.bytes.len());
        bytes.extend_from_slice(&self.bytes);
        append(&mut bytes, &other.bytes);
        Self::from_wtf8(bytes)
    }

    /// `self.repeat(count)`.
    ///
    /// # Errors
    ///
    /// [`StringError::TooLong`] past [`MAX_BYTE_LENGTH`], checked before copying.
    pub fn repeat(&self, count: u64) -> Result<Self, StringError> {
        let total = u64::from(self.byte_len()).saturating_mul(count);
        let mut bytes = Vec::with_capacity(check_byte_length(total)? as usize);
        for _ in 0..count {
            append(&mut bytes, &self.bytes);
        }
        Self::from_wtf8(bytes)
    }

    /// The length of the WTF-8 bytes.
    #[must_use]
    pub fn byte_len(&self) -> u32 {
        // At most MAX_BYTE_LENGTH, checked when made.
        small(self.bytes.len())
    }

    /// The value of `length`: the UTF-16 units.
    #[must_use]
    pub fn len(&self) -> u32 {
        self.utf16_len
    }

    /// Whether the string is `""`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The flags: [`FLAG_ASCII`], [`FLAG_LONE_SURROGATES`], [`FLAG_INTERNED`], [`FLAG_INDEX_BUILT`].
    #[must_use]
    pub fn flags(&self) -> u32 {
        self.flags.get()
    }

    /// Whether every byte is ASCII.
    #[must_use]
    pub fn is_ascii(&self) -> bool {
        self.flags() & FLAG_ASCII != 0
    }

    /// Whether the string holds a lone surrogate.
    #[must_use]
    pub fn has_lone_surrogates(&self) -> bool {
        self.flags() & FLAG_LONE_SURROGATES != 0
    }

    /// Marks the string as the interned copy of its value.
    pub fn mark_interned(&self) {
        self.flags.set(self.flags() | FLAG_INTERNED);
    }

    /// The WTF-8 bytes.
    #[must_use]
    pub fn as_wtf8(&self) -> &[u8] {
        &self.bytes
    }

    /// The hash of the bytes, computed on the first call and kept; never 0.
    #[must_use]
    pub fn hash(&self) -> u32 {
        if self.hash.get() == 0 {
            self.hash.set(hash_bytes(&self.bytes));
        }
        self.hash.get()
    }

    /// The kept hash, or 0 before the first [`JsString::hash`].
    #[must_use]
    pub fn cached_hash(&self) -> u32 {
        self.hash.get()
    }

    /// The entries of the UTF-16 index, 0 while it is not built.
    #[must_use]
    pub fn index_entries(&self) -> usize {
        self.index.get().map_or(0, |entries| entries.len())
    }

    /// The UTF-16 units, in order.
    pub fn utf16_units(&self) -> impl Iterator<Item = u16> + '_ {
        units_from(&self.bytes, 0)
    }

    /// The byte offset of the code point that holds the unit at `index` (both halves of a pair give the pair's);
    /// the byte length for `index == len`; `None` past it (`rt_string_utf16_index`).
    #[must_use]
    pub fn byte_offset(&self, index: u32) -> Option<u32> {
        match index.cmp(&self.len()) {
            Ordering::Greater => None,
            Ordering::Equal => Some(self.byte_len()),
            Ordering::Less if self.is_ascii() => Some(index),
            Ordering::Less => Some(self.locate(index).offset),
        }
    }

    /// The UTF-16 unit at `index`, or `None` past the end.
    #[must_use]
    pub fn code_unit_at(&self, index: u32) -> Option<u16> {
        if index >= self.len() {
            return None;
        }
        if self.is_ascii() {
            return Some(u16::from(self.bytes[index as usize]));
        }
        let entry = self.locate(index);
        let (code_point, _) = decode(&self.bytes, entry.offset as usize);
        let [first, second] = utf16_of(code_point);
        Some(if index == entry.position { first } else { second })
    }

    /// The code point that holds the unit at `index`, which is under the length, read through the index.
    fn locate(&self, index: u32) -> IndexEntry {
        let entries = self.index.get_or_init(|| {
            self.flags.set(self.flags() | FLAG_INDEX_BUILT);
            build_index(&self.bytes)
        });
        locate_from(&self.bytes, entries[(index / INDEX_STRIDE) as usize], index)
    }

    /// The order of `<` on strings: UTF-16 code-unit order (`rt_string_compare`).
    #[must_use]
    pub fn compare(&self, other: &Self) -> Ordering {
        compare_bytes(&self.bytes, &other.bytes)
    }

    /// The string as UTF-8 for leaving the process: each lone surrogate becomes U+FFFD (FR-014).
    #[must_use]
    pub fn to_utf8(&self) -> Cow<'_, str> {
        if let Ok(text) = std::str::from_utf8(&self.bytes) {
            return Cow::Borrowed(text);
        }
        let mut out = String::with_capacity(self.bytes.len());
        let mut at = 0;
        while at < self.bytes.len() {
            let (code_point, width) = decode(&self.bytes, at);
            out.push(char::from_u32(code_point).unwrap_or(REPLACEMENT));
            at += width;
        }
        Cow::Owned(out)
    }
}

impl FromStr for JsString {
    type Err = StringError;

    /// A string with the bytes of `text`.
    fn from_str(text: &str) -> Result<Self, StringError> {
        Self::from_wtf8(text.as_bytes().to_vec())
    }
}

/// Equality compares bytes (FR-013).
impl PartialEq for JsString {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl Eq for JsString {}

impl fmt::Debug for JsString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JsString({:?}, flags {:#x})", self.to_utf8(), self.flags())
    }
}

/// The UTF-16 units of WTF-8 `bytes`, and the flags that say what is in them.
pub(crate) fn measure(bytes: &[u8]) -> (u32, u32) {
    if bytes.is_ascii() {
        return (small(bytes.len()), FLAG_ASCII);
    }
    let (mut units, mut flags, mut at) = (0_u32, 0, 0);
    while at < bytes.len() {
        let (code_point, width) = decode(bytes, at);
        if is_surrogate(code_point) {
            flags |= FLAG_LONE_SURROGATES;
        }
        units += utf16_width(code_point);
        at += width;
    }
    (units, flags)
}

/// The hash of a string with these bytes; never 0.
pub(crate) const fn hash_bytes(bytes: &[u8]) -> u32 {
    let (mut hash, mut at) = (FNV_OFFSET, 0);
    while at < bytes.len() {
        // `From` is not const; the conversion only widens.
        hash = (hash ^ bytes[at] as u32).wrapping_mul(FNV_PRIME);
        at += 1;
    }
    if hash == 0 { 1 } else { hash }
}

/// UTF-16 code-unit order of WTF-8 texts: bytes are compared up to the first difference, and from the code point that
/// holds it, UTF-16 units (004 research R2).
pub(crate) fn compare_bytes(a: &[u8], b: &[u8]) -> Ordering {
    let mut start = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    while start > 0 && is_continuation(a.get(start).or_else(|| b.get(start))) {
        start -= 1;
    }
    units_from(a, start).cmp(units_from(b, start))
}

/// The code point that holds the unit at `index`, which is under the length, walking from the one of `at`.
pub(crate) fn locate_from(bytes: &[u8], mut at: IndexEntry, index: u32) -> IndexEntry {
    loop {
        let (code_point, width) = decode(bytes, at.offset as usize);
        let units = utf16_width(code_point);
        if index < at.position + units {
            return at;
        }
        at = IndexEntry { offset: at.offset + small(width), position: at.position + units };
    }
}

/// `n`, which is at most a string's byte length, as a `u32`.
fn small(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The low byte of `v`.
fn low_byte(v: u32) -> u8 {
    v.to_le_bytes()[0]
}

fn is_surrogate(code_point: u32) -> bool {
    (LEADS..AFTER_SURROGATES).contains(&code_point)
}

fn is_continuation(byte: Option<&u8>) -> bool {
    byte.is_some_and(|b| b & 0xC0 == 0x80)
}

/// The UTF-16 units of a code point: 2 from U+10000, else 1.
fn utf16_width(code_point: u32) -> u32 {
    if code_point >= SUPPLEMENTARY { 2 } else { 1 }
}

/// The UTF-16 units of a code point; the second is 0 when it takes one.
pub(crate) fn utf16_of(code_point: u32) -> [u16; 2] {
    let unit = |v: u32| {
        let [a, b, _, _] = v.to_le_bytes();
        u16::from_le_bytes([a, b])
    };
    if code_point >= SUPPLEMENTARY {
        let v = code_point - SUPPLEMENTARY;
        [unit(LEADS + (v >> 10)), unit(TRAILS + (v & 0x3FF))]
    } else {
        [unit(code_point), 0]
    }
}

/// The code point at `at`, which starts one, in WTF-8 written by this module, and its byte width.
pub(crate) fn decode(bytes: &[u8], at: usize) -> (u32, usize) {
    let tail = |i: usize| u32::from(bytes[at + i] & 0x3F);
    let lead = u32::from(bytes[at]);
    match bytes[at] {
        0x00..=0x7F => (lead, 1),
        0xC0..=0xDF => (((lead & 0x1F) << 6) | tail(1), 2),
        0xE0..=0xEF => (((lead & 0x0F) << 12) | (tail(1) << 6) | tail(2), 3),
        _ => (((lead & 0x07) << 18) | (tail(1) << 12) | (tail(2) << 6) | tail(3), 4),
    }
}

/// Appends the WTF-8 of a code point, a lone surrogate included.
pub(crate) fn encode(out: &mut Vec<u8>, code_point: u32) {
    let tail = |shift: u32| low_byte(0x80 | ((code_point >> shift) & 0x3F));
    match code_point {
        0..0x80 => out.push(low_byte(code_point)),
        0x80..0x800 => out.extend([low_byte(0xC0 | (code_point >> 6)), tail(0)]),
        0x800..SUPPLEMENTARY => out.extend([low_byte(0xE0 | (code_point >> 12)), tail(6), tail(0)]),
        _ => out.extend([low_byte(0xF0 | (code_point >> 18)), tail(12), tail(6), tail(0)]),
    }
}

/// The surrogate `bytes` start with, if any: the only 3-byte sequence that starts with 0xED and then 0xA0 or more.
fn surrogate(bytes: &[u8]) -> Option<u32> {
    (bytes.len() >= 3 && bytes[0] == 0xED && bytes[1] >= 0xA0).then(|| decode(bytes, 0).0)
}

/// The lone lead at the end of `left` and the lone trail at the start of `right`, which are one code point together.
fn pair(left: &[u8], right: &[u8]) -> Option<(u32, u32)> {
    let lead = left.len().checked_sub(3).and_then(|at| surrogate(&left[at..])).filter(|cp| *cp < TRAILS)?;
    let trail = surrogate(right).filter(|cp| *cp >= TRAILS)?;
    Some((lead, trail))
}

/// Whether `left + right` has a pair that neither has.
pub(crate) fn joins(left: &[u8], right: &[u8]) -> bool {
    pair(left, right).is_some()
}

/// The 4 bytes of the code point that the end of `left` and the start of `right` make together, if any.
pub(crate) fn joined_pair(left: &[u8], right: &[u8]) -> Option<[u8; 4]> {
    let (lead, trail) = pair(left, right)?;
    let mut bytes = Vec::with_capacity(4);
    encode(&mut bytes, SUPPLEMENTARY + ((lead - LEADS) << 10) + (trail - TRAILS));
    bytes.try_into().ok()
}

/// Appends WTF-8 `bytes` to `out`, joining a lone lead at the end of `out` and a lone trail at the start of `bytes`.
pub(crate) fn append(out: &mut Vec<u8>, bytes: &[u8]) {
    if let Some(pair) = joined_pair(out, bytes) {
        out.truncate(out.len() - 3);
        out.extend_from_slice(&pair);
        out.extend_from_slice(&bytes[3..]);
    } else {
        out.extend_from_slice(bytes);
    }
}

/// The UTF-16 units of WTF-8 `bytes` from the code point at `at`.
pub(crate) fn units_from(bytes: &[u8], mut at: usize) -> impl Iterator<Item = u16> + '_ {
    let mut pending = None;
    std::iter::from_fn(move || {
        if let Some(unit) = pending.take() {
            return Some(unit);
        }
        if at >= bytes.len() {
            return None;
        }
        let (code_point, width) = decode(bytes, at);
        at += width;
        let [first, second] = utf16_of(code_point);
        if code_point >= SUPPLEMENTARY {
            pending = Some(second);
        }
        Some(first)
    })
}

/// The UTF-16 index of WTF-8 `bytes`: for each multiple of [`INDEX_STRIDE`] under the length, the code point that
/// holds that unit (a code point takes at most two units, so it holds at most one mark).
pub(crate) fn build_index(bytes: &[u8]) -> Box<[IndexEntry]> {
    let mut entries = Vec::new();
    let (mut at, mut position) = (0, 0_u32);
    while at < bytes.len() {
        let (code_point, width) = decode(bytes, at);
        let units = utf16_width(code_point);
        if small(entries.len()) * INDEX_STRIDE < position + units {
            entries.push(IndexEntry { offset: small(at), position });
        }
        at += width;
        position += units;
    }
    entries.into()
}
