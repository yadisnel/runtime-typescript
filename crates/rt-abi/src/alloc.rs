//! Allocation for compiled code: objects by region, and arrays with their buffers.

use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::Region;
use rt_gc::object::{Elements, header, is_object, kind};
use rt_gc::{Arena, Heap, OutOfMemory, core_ctx};

use crate::array::{Array, ELEMENTS_OFFSET, buffer_size, grown_capacity};

/// The region compiled code asks for: 1 is the current arena, or the heap when there is none; anything else, the heap.
#[must_use]
pub const fn region(value: u8) -> Region {
    if value == Region::Arena as u8 { Region::Arena } else { Region::Heap }
}

/// A zeroed object of `size` bytes in `region`.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room.
pub fn allocate(type_id: u32, size: usize, region: Region) -> Result<NonNull<u8>, OutOfMemory> {
    if region == Region::Arena { Arena::try_alloc(type_id, size) } else { Heap::try_alloc(type_id, size) }
}

/// The region for something that `owner` will point to and that must live as long: an arena object of the current
/// arena shares it, and one of an arena around it takes the heap, which the arenas in use keep alive.
///
/// # Safety
///
/// `owner` is a live object.
#[must_use]
pub unsafe fn region_beside(owner: NonNull<u8>) -> Region {
    // SAFETY: the caller's contract.
    let in_arena = unsafe { header(owner) }.region() == Region::Arena;
    if in_arena && Arena::current_holds(owner.as_ptr()) { Region::Arena } else { Region::Heap }
}

/// The region for an object that will hold `held`, any word: the current arena when it is the address of something in
/// an arena or in the frame of a function, whose fields may point to one, and else the heap.
#[must_use]
pub fn region_to_hold(held: *const u8) -> Region {
    let here = 0_u8;
    let frames = (&raw const here).addr()..core_ctx::with(core_ctx::CoreContext::stack_base).addr();
    let in_frame = is_object(held.addr()) && frames.contains(&held.addr());
    if in_frame || Arena::contains(held) { Region::Arena } else { Region::Heap }
}

/// An empty buffer for `capacity` elements.
pub(crate) fn new_buffer(
    (elem_type, elem_size): (u32, u32),
    capacity: i64,
    region: Region,
) -> Result<NonNull<Elements>, OutOfMemory> {
    let size = buffer_size(capacity, elem_size).ok_or(OutOfMemory { size: usize::MAX })?;
    let buffer = allocate(kind::ELEMENTS, size, region)?.cast::<Elements>();
    // SAFETY: a new object with room for the preamble.
    unsafe {
        (*buffer.as_ptr()).elem_type = elem_type;
        (*buffer.as_ptr()).elem_size = elem_size;
    }
    Ok(buffer)
}

/// Makes the memory of `to` be erased when it is freed if that of `from`, whose bytes it takes, is: a copy of a key is
/// one.
///
/// # Safety
///
/// Both are live.
pub(crate) unsafe fn mark_alike(from: NonNull<Elements>, to: NonNull<Elements>) {
    // SAFETY: the caller's contract.
    unsafe {
        // What stays in its arena is erased with it.
        let regions = [header(from.cast()).region(), header(to.cast()).region()];
        if from.as_ref().elem_type == kind::RAW && regions.contains(&Region::Heap) && Heap::is_secret(from.cast()) {
            Heap::mark_secret(to.cast());
        }
    }
}

/// Makes `buffer`, with room for `capacity` elements, the one of `array`.
///
/// # Safety
///
/// Both are live, `array` is writable, and `buffer` lives as long as it.
pub(crate) unsafe fn set_buffer(array: NonNull<Array>, buffer: NonNull<Elements>, capacity: i64) {
    let object = array.as_ptr();
    // SAFETY: the caller's contract. An arena buffer only goes to an arena array, so the barrier finds nothing.
    unsafe {
        let _ = write_barrier(array.cast(), (&raw const (*object).elements).cast(), buffer.as_ptr().cast());
        (*object).elements = buffer.as_ptr().cast::<u8>().add(ELEMENTS_OFFSET);
        (*object).capacity = capacity;
    }
}

/// An empty array of the type `type_id`, with room for `capacity` elements of `elem_size` bytes, whose pointers are
/// those of the type `elem_type`.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room or no memory could hold the capacity.
pub fn new_array(type_id: u32, elem: (u32, u32), capacity: i64, region: Region) -> Result<NonNull<u8>, OutOfMemory> {
    // First the array, so that a collection between the two never makes the buffer older than what points to it.
    let array = allocate(type_id, size_of::<Array>(), region)?;
    if capacity != 0 {
        let _alive = Heap::root(array);
        let buffer = new_buffer(elem, capacity, region)?;
        // SAFETY: two new objects of the same region.
        unsafe { set_buffer(array.cast(), buffer, capacity) };
    }
    Ok(array)
}

/// Makes room in `array`, whose elements are `elem`, for `needed` of them, doubling its capacity.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room; the array is as before.
///
/// # Safety
///
/// `array` is a live array of elements of that type and size, and the caller keeps it alive.
pub unsafe fn grow(array: NonNull<u8>, elem: (u32, u32), needed: i64) -> Result<(), OutOfMemory> {
    let object = array.cast::<Array>();
    // SAFETY: the caller's contract.
    let (length, capacity, old) =
        unsafe { ((*object.as_ptr()).length, (*object.as_ptr()).capacity, (*object.as_ptr()).elements) };
    if needed <= capacity {
        return Ok(());
    }
    let capacity = grown_capacity(capacity, needed);
    // SAFETY: the caller's contract.
    let region = unsafe { region_beside(array) };
    let buffer = new_buffer(elem, capacity, region)?;
    if let Some(old) = NonNull::new(old) {
        // The old buffer holds `length` elements, so their bytes fit in memory.
        let bytes = usize::try_from(length).unwrap_or(0) * elem.1 as usize;
        // SAFETY: both buffers have room for the elements in use, and the new one is apart from the old one.
        unsafe {
            buffer.cast::<u8>().add(ELEMENTS_OFFSET).copy_from_nonoverlapping(old, bytes);
            object.as_ref().buffer().inspect(|old| mark_alike(*old, buffer));
        }
    }
    // SAFETY: a live array and a buffer beside it.
    unsafe { set_buffer(object, buffer, capacity) };
    Ok(())
}

/// `array` when it is in the heap, and else a copy of it there.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room.
///
/// # Safety
///
/// `array` is a live array whose elements are not in an arena, and the caller keeps it alive.
pub unsafe fn kept(array: NonNull<u8>) -> Result<NonNull<u8>, OutOfMemory> {
    // SAFETY: the caller's contract.
    let (of_array, list) = unsafe { (header(array), array.cast::<Array>().as_ref()) };
    if of_array.region() != Region::Arena {
        return Ok(array);
    }
    let elem = list.buffer().map_or((kind::RAW, 0), |buffer| {
        // SAFETY: the buffer of a live array.
        unsafe { (buffer.as_ref().elem_type, buffer.as_ref().elem_size) }
    });
    let copy = new_array(of_array.type_id(), elem, list.length, Region::Heap)?;
    // The buffer holds `length` elements, so their bytes fit in memory.
    let bytes = usize::try_from(list.length).unwrap_or(0) * elem.1 as usize;
    // SAFETY: the copy is a new array with room for the elements in use.
    unsafe {
        let made = copy.cast::<Array>().as_ptr();
        if bytes != 0 {
            (*made).elements.copy_from_nonoverlapping(list.elements, bytes);
            list.buffer().zip((*made).buffer()).inspect(|(old, new)| mark_alike(*old, *new));
        }
        (*made).length = list.length;
    }
    Ok(copy)
}
