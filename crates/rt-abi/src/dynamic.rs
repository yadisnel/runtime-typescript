//! Values whose type only the running program knows: a value as an `unknown` is held, an array of them, and
//! an object with any keys, which is what `JSON.parse` makes.
//!
//! The object has its keys in an array of strings and its values in an array of `unknown`, both in the order of
//! ECMAScript: the array indices by number and then the rest as they were added. One with more than [`FEW`] keys has a
//! hash table of their places too.

use std::hash::{BuildHasher, RandomState};
use std::ptr::NonNull;
use std::sync::OnceLock;

use rt_gc::generations::{write_barrier, write_barrier_ambiguous};
use rt_gc::header::{Header, Region};
use rt_gc::object::{NULL, UNDEFINED, header, is_object, kind};
use rt_gc::type_info::{HELD_BIGINT, HELD_CLOSURE, HELD_OPTIONAL, HELD_POINTER, HELD_UNION};
use rt_gc::{Heap, OutOfMemory, TypeInfo};

use crate::alloc::{allocate, grow, new_array, region_to_hold};
use crate::array::Array;
use crate::string_object::{MakeError, bytes, from_wtf8};

/// The elements of an array of strings and of one of `unknown`.
const STRINGS: (u32, u32) = (kind::POINTER, 8);
const UNKNOWNS: (u32, u32) = (kind::UNION_24, 24);
/// The keys that are looked for one by one.
const FEW: usize = 8;
/// A place of the table without a key; the others have the place of the key plus one.
const EMPTY: u32 = 0;
/// The offsets of the number of slots of a table and of its slots, after the header.
const TABLE_COUNT: usize = 8;
const TABLE_SLOTS: usize = 16;

/// The tags of the ways to hold a value whose type is not known, in the order of `contracts/layouts.md`.
mod tag {
    pub const BOOLEAN: u64 = 0;
    pub const I64: u64 = 1;
    pub const U64: u64 = 2;
    pub const NUMBER: u64 = 3;
    pub const POINTER: u64 = 4;
    pub const BIGINT: u64 = 5;
    pub const CLOSURE: u64 = 6;
}

/// 2^53, the last integer up to which a `number` has them all.
const LAST_EXACT: u64 = 1 << 53;

/// A value whose type is not known: the general union of a `boolean`, an `i64`, a `u64`, a `number`, a pointer, a
/// `bigint` and a function (`contracts/layouts.md`). An integer is a `number` up to 2^53, and past it an `i64` when
/// it has room for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Unknown {
    tag: u64,
    payload: [u64; 2],
}

impl Unknown {
    /// `null`.
    pub const NULL: Self = Self::pointer(NULL);
    /// `undefined`.
    pub const UNDEFINED: Self = Self::pointer(UNDEFINED);

    const fn pointer(address: usize) -> Self {
        Self { tag: tag::POINTER, payload: [address as u64, 0] }
    }

    /// `true` or `false`.
    #[must_use]
    pub fn boolean(value: bool) -> Self {
        Self { tag: tag::BOOLEAN, payload: [value.into(), 0] }
    }

    /// A number.
    #[must_use]
    pub fn number(value: f64) -> Self {
        Self { tag: tag::NUMBER, payload: [value.to_bits(), 0] }
    }

    /// An `i64`.
    fn signed(value: i64) -> Self {
        if value.unsigned_abs() > LAST_EXACT {
            return Self { tag: tag::I64, payload: [value.cast_unsigned(), 0] };
        }
        Self::number(joined(i32::try_from(value >> 32).unwrap_or(0).into(), value.cast_unsigned()))
    }

    /// A `u64`.
    fn unsigned(value: u64) -> Self {
        match i64::try_from(value) {
            Ok(value) => Self::signed(value),
            Err(_) => Self { tag: tag::U64, payload: [value, 0] },
        }
    }

    /// A string or an object.
    #[must_use]
    pub fn object(object: NonNull<u8>) -> Self {
        Self::pointer(object.as_ptr().expose_provenance())
    }

    /// The object it is.
    #[must_use]
    pub fn as_object(self) -> Option<NonNull<u8>> {
        let address =
            usize::try_from(self.payload[0]).ok().filter(|address| self.tag == tag::POINTER && is_object(*address))?;
        NonNull::new(std::ptr::with_exposed_provenance_mut(address))
    }

    /// The `number` it is held as.
    #[must_use]
    pub fn as_number(self) -> Option<f64> {
        (self.tag == tag::NUMBER).then(|| f64::from_bits(self.payload[0]))
    }
}

/// How a field of a type that is not known holds its value, as the table of types says it: one of the ways of
/// [`Unknown`].
pub(crate) const HELD_UNKNOWN: u32 =
    HELD_UNION | 1 | 1 << 6 | 1 << 7 | 1 << 8 | HELD_POINTER | HELD_BIGINT | HELD_CLOSURE;

/// An [`Unknown`] in a field of an object. Compiled code writes only the first byte of its first word.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct UnknownField {
    tag: u8,
    payload: [u64; 2],
}

impl UnknownField {
    /// `undefined`.
    pub const UNDEFINED: Self = Self::new(Unknown::UNDEFINED);

    /// The field with `value`.
    #[must_use]
    pub const fn new(value: Unknown) -> Self {
        Self { tag: value.tag.to_le_bytes()[0], payload: value.payload }
    }

    /// The value.
    #[must_use]
    pub fn get(self) -> Unknown {
        Unknown { tag: self.tag.into(), payload: self.payload }
    }
}

/// How far from `place` is the value it holds as `held` says (`rt_gc::type_info`), and the bit of its way; or the value
/// itself when it is `null` or `undefined` behind a tag.
///
/// # Safety
///
/// `place` holds a value so.
pub(crate) unsafe fn held_at(place: *const u8, held: u32) -> Result<(usize, u32), Unknown> {
    /// The first tag that is `null` or `undefined` of an optional value.
    const IS_NULL: u8 = 1;
    let ways = held & (HELD_OPTIONAL - 1);
    if held & (HELD_UNION | HELD_OPTIONAL) == 0 {
        return Ok((0, ways));
    }
    // SAFETY: the caller's contract: a tag comes before the value of these two forms.
    let tag = unsafe { place.read() };
    if held & HELD_UNION != 0 {
        let way = (0..tag).fold(ways, |left, _| left & left.wrapping_sub(1));
        return Ok((8, way.isolate_lowest_one()));
    }
    match tag {
        0 => Ok((alignment(ways), ways)),
        IS_NULL => Err(Unknown::NULL),
        _ => Err(Unknown::UNDEFINED),
    }
}

/// The value at `place` of a list, held as `held` says.
///
/// # Safety
///
/// `place` holds a value so.
unsafe fn read_held(place: *const u8, held: u32) -> Unknown {
    // SAFETY: the caller's contract.
    unsafe {
        match held_at(place, held) {
            Ok((at, way)) => read_way(place.add(at), way),
            Err(absent) => absent,
        }
    }
}

/// The alignment of a value held in the way of the bit `way`.
pub(crate) fn alignment(way: u32) -> usize {
    match way.trailing_zeros() {
        0 | 1 => 1,
        2 => 2,
        3..=5 => 4,
        11 => 16,
        _ => 8,
    }
}

/// The value at `place`, held in the way of the bit `way`.
///
/// # Safety
///
/// `place` holds a value so.
unsafe fn read_way(place: *const u8, way: u32) -> Unknown {
    let place = place.cast::<std::ffi::c_void>();
    // SAFETY: the caller's contract.
    unsafe {
        match way.trailing_zeros() {
            0 => Unknown::boolean(place.cast::<u8>().read() != 0),
            1 => Unknown::number(place.cast::<u8>().read().into()),
            2 => Unknown::number(place.cast::<i16>().read().into()),
            3 => Unknown::number(place.cast::<i32>().read().into()),
            4 => Unknown::number(place.cast::<u32>().read().into()),
            5 => Unknown::number(place.cast::<f32>().read().into()),
            6 => Unknown::signed(place.cast::<i64>().read()),
            7 => Unknown::unsigned(place.cast::<u64>().read()),
            8 => Unknown::number(place.cast::<f64>().read()),
            9 => Unknown { tag: tag::POINTER, payload: [place.cast::<u64>().read(), 0] },
            10 => Unknown { tag: tag::BIGINT, payload: [place.cast::<u64>().read(), 0] },
            12 => Unknown { tag: tag::CLOSURE, payload: place.cast::<[u64; 2]>().read() },
            _ => Unknown::UNDEFINED,
        }
    }
}

/// The integer whose high half is `high` and whose bits are `bits`, one that a double has.
fn joined(high: f64, bits: u64) -> f64 {
    const HALF: f64 = 4_294_967_296.0;
    high * HALF + f64::from(u32::try_from(bits & u64::from(u32::MAX)).unwrap_or(0))
}

/// The element `at` of `list`, whose places are `first` and `others`.
///
/// # Safety
///
/// `list` is a live list of those places with that element.
unsafe fn read_place(list: NonNull<u8>, (first, others): (u32, &[u32]), at: usize) -> Unknown {
    // SAFETY: the caller's contract.
    unsafe {
        if first == 0 {
            read_held(list.as_ptr().add(others[at * 2] as usize), others[at * 2 + 1])
        } else {
            read_held(slot::<u8>(list, at * first as usize), others[0])
        }
    }
}

/// The element `at` of `list`, an array or a tuple: `undefined` past its end and for any other object.
///
/// # Safety
///
/// `list` is a live object.
pub(crate) unsafe fn unknown_element(list: NonNull<u8>, at: usize) -> Unknown {
    // SAFETY: the caller's contract.
    let id = unsafe { header(list) }.type_id();
    let places = if TypeInfo::is_list(id) { TypeInfo::places(id).split_first() } else { None };
    let Some((first, others)) = places else { return Unknown::UNDEFINED };
    // SAFETY: a live list, and an element that it has.
    unsafe {
        let count = if *first == 0 { others.len() / 2 } else { length(list) };
        if at < count { read_place(list, (*first, others), at) } else { Unknown::UNDEFINED }
    }
}

/// How many elements `list` has. None when it is no list.
///
/// # Safety
///
/// `list` is a live object.
pub(crate) unsafe fn list_length(list: NonNull<u8>) -> Option<i64> {
    // SAFETY: the caller's contract.
    let id = unsafe { header(list) }.type_id();
    if !TypeInfo::is_list(id) {
        return None;
    }
    let count = match TypeInfo::places(id) {
        [0, places @ ..] => places.len() / 2,
        // SAFETY: a live array.
        _ => unsafe { length(list) },
    };
    i64::try_from(count).ok()
}

/// The elements of `list` as an array of `unknown`: `list` itself when it is one, and else a new one. None when
/// it is no list.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room.
///
/// # Safety
///
/// `list` is a live object that the caller keeps alive.
pub(crate) unsafe fn unknown_elements(list: NonNull<u8>) -> Result<Option<NonNull<u8>>, OutOfMemory> {
    // SAFETY: the caller's contract.
    let id = unsafe { header(list) }.type_id();
    let Some(unknown) = TypeInfo::unknown_list().filter(|_| TypeInfo::is_list(id)) else { return Ok(None) };
    if id == unknown {
        return Ok(Some(list));
    }
    let (first, others) = TypeInfo::places(id).split_first().expect("the places of a list");
    // SAFETY: a live array.
    let count = if *first == 0 { others.len() / 2 } else { unsafe { length(list) } };
    let made = new_array(unknown, UNKNOWNS, i64::try_from(count).unwrap_or(i64::MAX), region_to_hold(list.as_ptr()))?;
    for at in 0..count {
        // SAFETY: a place of a live list, held as its type says, and an element that the new array has room for.
        unsafe { set_unknown(made, at, read_place(list, (*first, others), at)) };
    }
    // SAFETY: a new array, whose elements are all there.
    unsafe {
        (*made.cast::<Array>().as_ptr()).length = i64::try_from(count).unwrap_or(i64::MAX);
    }
    Ok(Some(made))
}

/// An object with any keys.
#[derive(Debug)]
#[repr(C)]
struct Fields {
    header: Header,
    keys: *mut u8,
    values: *mut u8,
    /// The table of places, or null: after its header, the number of its slots, a power of two, and the slots.
    table: *mut u8,
}

/// The number of elements of an array.
///
/// # Safety
///
/// `array` is a live array.
unsafe fn length(array: NonNull<u8>) -> usize {
    // SAFETY: the caller's contract.
    usize::try_from(unsafe { (*array.cast::<Array>().as_ptr()).length }).unwrap_or(0)
}

/// Where the element `at` of an array of `T` is.
///
/// # Safety
///
/// `array` is a live array of `T` with room for that element.
unsafe fn slot<T>(array: NonNull<u8>, at: usize) -> *mut T {
    // SAFETY: the caller's contract; the elements are aligned to 16.
    unsafe { (*array.cast::<Array>().as_ptr()).elements.cast::<std::ffi::c_void>().cast::<T>().add(at) }
}

/// Puts `value` in an array of `unknown`, in the place of the element `at`.
///
/// # Safety
///
/// `array` is a live array of `unknown` of the heap with room for that element, and what `value` points to is live.
pub(crate) unsafe fn set_unknown(array: NonNull<u8>, at: usize, value: Unknown) {
    // SAFETY: the caller's contract. An object of the heap never gets one of an arena here.
    unsafe {
        let place = slot::<Unknown>(array, at);
        for (word, at) in value.payload.iter().zip([8, 16]) {
            let _ = write_barrier_ambiguous(array, place.cast::<u8>().add(at), usize::try_from(*word).unwrap_or(0));
        }
        place.write(value);
    }
}

/// Adds `undefined` to an array of `unknown` and gives its place.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room.
///
/// # Safety
///
/// `array` is a live array of `unknown` of the heap that the caller keeps alive.
pub(crate) unsafe fn push_undefined(array: NonNull<u8>) -> Result<usize, OutOfMemory> {
    // SAFETY: the caller's contract; the array has room after it grows.
    unsafe {
        let at = length(array);
        let after = i64::try_from(at + 1).unwrap_or(i64::MAX);
        grow(array, UNKNOWNS, after)?;
        slot::<Unknown>(array, at).write(Unknown::UNDEFINED);
        (*array.cast::<Array>().as_ptr()).length = after;
        Ok(at)
    }
}

/// An empty array of the type `list`, one of arrays of `unknown`.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room.
pub(crate) fn new_list(list: u32) -> Result<NonNull<u8>, OutOfMemory> {
    new_array(list, UNKNOWNS, 0, Region::Heap)
}

/// The table of `object`, one with any keys, and its bytes; none while it has few keys.
///
/// # Safety
///
/// `object` is a live one.
pub(crate) unsafe fn table_size(object: NonNull<u8>) -> Option<(NonNull<u8>, usize)> {
    // SAFETY: the caller's contract; a table starts with the number of its slots.
    unsafe {
        let table = NonNull::new((*object.cast::<Fields>().as_ptr()).table)?;
        let slots = table.add(TABLE_COUNT).cast::<u32>().read() as usize;
        Some((table, TABLE_SLOTS + slots * size_of::<u32>()))
    }
}

/// Makes `table` the one of `object`, whose keys are in the places it says.
///
/// # Safety
///
/// `object` is a live one with any keys, and `table` a live table; both are of the heap.
pub(crate) unsafe fn set_table(object: NonNull<u8>, table: NonNull<u8>) {
    let made = Dynamic(object.cast());
    // SAFETY: the caller's contract.
    made.point(unsafe { &raw mut (*made.0.as_ptr()).table }, table);
}

fn hash(key: &[u8]) -> usize {
    /// The keys come from the network, so nobody outside may know where they go.
    static STATE: OnceLock<RandomState> = OnceLock::new();
    let hash = STATE.get_or_init(RandomState::new).hash_one(key);
    usize::try_from(hash & u64::from(u32::MAX)).unwrap_or(0)
}

/// The array index that `key` is.
fn array_index(key: &[u8]) -> Option<u32> {
    let is_written = key == b"0" || (key.len() <= 10 && key.first().is_some_and(|first| (b'1'..=b'9').contains(first)));
    let text = std::str::from_utf8(key).ok().filter(|_| is_written)?;
    text.parse().ok().filter(|index| *index != u32::MAX)
}

/// An object with any keys, in the heap.
#[derive(Clone, Copy, Debug)]
pub struct Dynamic(NonNull<Fields>);

impl Dynamic {
    /// An empty object, whose values will be in an array of the type `list`. `keep` makes it reachable before it gets
    /// what it needs.
    ///
    /// # Errors
    ///
    /// [`OutOfMemory`] when the core has no room.
    pub(crate) fn new(list: u32, keep: impl FnOnce(NonNull<u8>)) -> Result<Self, OutOfMemory> {
        let object = allocate(kind::DYNAMIC, size_of::<Fields>(), Region::Heap)?;
        keep(object);
        let made = Self(object.cast());
        let _alive = Heap::root(object);
        let keys = new_array(kind::ARRAY, STRINGS, 0, Region::Heap)?;
        // SAFETY: a live object, which is as large as its fields.
        made.point(unsafe { &raw mut (*made.0.as_ptr()).keys }, keys);
        let values = new_list(list)?;
        // SAFETY: as above.
        made.point(unsafe { &raw mut (*made.0.as_ptr()).values }, values);
        Ok(made)
    }

    /// `object` when it is one with any keys.
    ///
    /// # Safety
    ///
    /// `object` is a live object, and stays alive while the result is used.
    #[must_use]
    pub unsafe fn of(object: NonNull<u8>) -> Option<Self> {
        // SAFETY: the caller's contract.
        (unsafe { header(object) }.type_id() == kind::DYNAMIC).then_some(Self(object.cast()))
    }

    /// Stores `value` in one of its fields.
    fn point(self, field: *mut *mut u8, value: NonNull<u8>) {
        // SAFETY: a field of a live object, and a live one; both are of the heap.
        unsafe {
            let _ = write_barrier(self.0.cast(), field.cast_const().cast(), value.as_ptr());
            field.write(value.as_ptr());
        }
    }

    /// The array of its keys.
    ///
    /// # Panics
    ///
    /// Never: an object has its arrays from the start.
    #[must_use]
    pub fn keys(self) -> NonNull<u8> {
        // SAFETY: a live object.
        NonNull::new(unsafe { (*self.0.as_ptr()).keys }).expect("an object with its keys")
    }

    /// The array of its values.
    ///
    /// # Panics
    ///
    /// Never, as [`Self::keys`].
    #[must_use]
    pub fn values(self) -> NonNull<u8> {
        // SAFETY: a live object.
        NonNull::new(unsafe { (*self.0.as_ptr()).values }).expect("an object with its values")
    }

    fn key<'a>(self, at: usize) -> &'a [u8] {
        // SAFETY: the callers ask for a key of a live object, which is a string.
        unsafe { bytes(slot::<NonNull<u8>>(self.keys(), at).read()) }
    }

    /// The slots of the table.
    fn table<'a>(self) -> Option<&'a mut [u32]> {
        // SAFETY: a live object, whose table starts with the number of its slots; one core uses it.
        unsafe {
            let table = NonNull::new((*self.0.as_ptr()).table)?.as_ptr();
            let slots = table.add(TABLE_SLOTS).cast::<std::ffi::c_void>().cast::<u32>();
            let count = table.add(TABLE_COUNT).cast::<std::ffi::c_void>().cast::<u32>().read();
            Some(std::slice::from_raw_parts_mut(slots, count as usize))
        }
    }

    /// The slot of `key` in a table: the one with its place, or the empty one where it goes.
    fn probe(self, table: &[u32], key: &[u8]) -> usize {
        let last = table.len() - 1;
        let mut at = hash(key) & last;
        while table[at] != EMPTY && self.key(table[at] as usize - 1) != key {
            at = (at + 1) & last;
        }
        at
    }

    /// The place of `key` among the keys.
    #[must_use]
    pub fn find(self, key: &[u8]) -> Option<usize> {
        if let Some(table) = self.table() {
            return (table[self.probe(table, key)] as usize).checked_sub(1);
        }
        // SAFETY: a live array.
        (0..unsafe { length(self.keys()) }).find(|at| self.key(*at) == key)
    }

    /// The place of `key`, which is added with the value `undefined` when it is not there.
    ///
    /// # Errors
    ///
    /// [`MakeError`] when the core has no room or the key is too long for a string.
    pub(crate) fn place(self, key: &[u8]) -> Result<usize, MakeError> {
        if let Some(at) = self.find(key) {
            return Ok(at);
        }
        let keys = self.keys();
        // SAFETY: live arrays of a live object, and there is room for the key when it is written.
        unsafe {
            let at = length(keys);
            let after = i64::try_from(at + 1).unwrap_or(i64::MAX);
            grow(keys, STRINGS, after)?;
            let string = from_wtf8(key, Region::Heap)?;
            let place = slot::<NonNull<u8>>(keys, at);
            let _ = write_barrier(keys, place.cast_const().cast(), string.as_ptr());
            place.write(string);
            (*keys.cast::<Array>().as_ptr()).length = after;
            push_undefined(self.values())?;
            self.index(at)?;
            Ok(at)
        }
    }

    /// Puts the last key, at the place `at`, in the table, which is made or doubled when it would be over half full.
    fn index(self, at: usize) -> Result<(), OutOfMemory> {
        let count = at + 1;
        if count <= FEW {
            return Ok(());
        }
        if self.table().is_none_or(|table| table.len() < count * 2) {
            return self.rebuild(count);
        }
        self.enter(at);
        Ok(())
    }

    fn enter(self, at: usize) {
        if let Some(table) = self.table() {
            let slot = self.probe(table, self.key(at));
            table[slot] = u32::try_from(at + 1).unwrap_or(EMPTY);
        }
    }

    /// Makes the table of the first `count` keys, with room for as many more.
    fn rebuild(self, count: usize) -> Result<(), OutOfMemory> {
        let slots = (count * 4).next_power_of_two();
        let object = allocate(kind::RAW, TABLE_SLOTS + slots * size_of::<u32>(), Region::Heap)?;
        // SAFETY: a new object with that room, whose slots are zero, which is empty.
        unsafe {
            object.add(TABLE_COUNT).cast::<u32>().write(u32::try_from(slots).unwrap_or(u32::MAX));
            self.point(&raw mut (*self.0.as_ptr()).table, object);
        }
        (0..count).for_each(|at| self.enter(at));
        Ok(())
    }

    /// Puts the array indices among its keys first, by number, once it has all of them.
    ///
    /// # Errors
    ///
    /// [`OutOfMemory`] when the core has no room.
    pub(crate) fn order(self) -> Result<(), OutOfMemory> {
        // SAFETY: a live array.
        let count = unsafe { length(self.keys()) };
        let mut sorted: Vec<(Option<u32>, usize)> = (0..count).map(|at| (array_index(self.key(at)), at)).collect();
        sorted.sort_by_key(|(index, at)| (index.is_none(), *index, *at));
        if sorted.iter().enumerate().all(|(to, (_, from))| to == *from) {
            return Ok(());
        }
        // SAFETY: the elements of two live arrays, each of which takes the place of another: what they point to was in
        // the same array, and a card of the collector covers each place that changes.
        unsafe {
            let keys: Vec<NonNull<u8>> = (0..count).map(|at| slot::<NonNull<u8>>(self.keys(), at).read()).collect();
            let values: Vec<Unknown> = (0..count).map(|at| slot::<Unknown>(self.values(), at).read()).collect();
            for (to, (_, from)) in sorted.into_iter().enumerate() {
                let place = slot::<NonNull<u8>>(self.keys(), to);
                let _ = write_barrier(self.keys(), place.cast_const().cast(), keys[from].as_ptr());
                place.write(keys[from]);
                set_unknown(self.values(), to, values[from]);
            }
        }
        if count > FEW { self.rebuild(count) } else { Ok(()) }
    }
}

/// Adds to `made`, an array of `unknown`, an object with the strings of `keys` as its keys and the elements of
/// `values`, an array of `unknown`, as their values.
///
/// # Errors
///
/// [`MakeError`] when the core has no room.
///
/// # Safety
///
/// Three live arrays of the heap that the caller keeps alive.
pub(crate) unsafe fn add_object(
    (keys, values): (NonNull<u8>, NonNull<u8>),
    made: NonNull<u8>,
) -> Result<(), MakeError> {
    // SAFETY: the caller's contract; both arrays have the element `at`, and the object is reached from `made`.
    unsafe {
        let place = push_undefined(made)?;
        let list = header(made).type_id();
        let object = Dynamic::new(list, |object| set_unknown(made, place, Unknown::object(object)))?;
        for at in 0..length(keys).min(length(values)) {
            let own = object.place(bytes(slot::<NonNull<u8>>(keys, at).read()))?;
            set_unknown(object.values(), own, slot::<Unknown>(values, at).read());
        }
        Ok(object.order()?)
    }
}
