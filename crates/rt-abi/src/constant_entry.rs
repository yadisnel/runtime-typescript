//! The copy of a constant that a program may write (015 FR-006): each core that evaluates one of these results gets its
//! own objects.

use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::{Header, Region};
use rt_gc::object::{header, kind};
use rt_gc::{Heap, OutOfMemory};

use crate::alloc::allocate;
use crate::array::{Array, ELEMENTS_OFFSET};
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::memory_error;
use crate::unwind::throwing;

/// What a map of a constant has for each object: where it starts and its bytes.
const OBJECT: usize = 2;
/// What it has for each pointer to an object of the constant: the number of the object that holds it, where it is in that
/// object, the number of the object it points to and how far from its start.
const POINTER: usize = 4;
/// The bytes of a pointer.
const WORD: usize = size_of::<*mut u8>();

/// The objects of the constant at `constant`, made again in the heap, and the first one of them. Its strings and large
/// `bigint`s, which nothing writes, stay where they are.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room.
///
/// # Safety
///
/// `constant` is a constant and `map` its map: the number of objects, [`OBJECT`] words for each one and [`POINTER`] words
/// for each pointer.
unsafe fn copy(constant: NonNull<u8>, map: &[u32]) -> Result<NonNull<u8>, OutOfMemory> {
    let (count, rest) = map.split_first().expect("a map starts with the number of objects");
    let count = *count as usize;
    let (objects, pointers) = rest.split_at(count * OBJECT);
    // A list of the new objects keeps them alive until the first one reaches them all.
    let list = crate::alloc::new_buffer((kind::POINTER, 8), i64::try_from(count).unwrap_or(i64::MAX), Region::Heap)?;
    let list = list.cast::<u8>();
    let alive = Heap::root(list);
    // SAFETY: the list has room for `count` pointers.
    let place = |at: u32| unsafe { list.add(ELEMENTS_OFFSET + at as usize * WORD) }.cast::<*mut u8>();
    for (at, object) in (0..).zip(objects.as_chunks::<OBJECT>().0) {
        let [start, size] = object.map(|word| word as usize);
        // SAFETY: the map says where the object is and its size, and the new one has that size. Until they are replaced,
        // its pointers are to the constant, which is always alive.
        unsafe {
            let from = constant.add(start);
            let made = allocate(header(from).type_id(), size, Region::Heap)?;
            let head = size_of::<Header>();
            made.add(head).copy_from_nonoverlapping(from.add(head), size - head);
            let _ = write_barrier(list, place(at).cast().as_ptr(), made.as_ptr());
            place(at).write(made.as_ptr());
        }
    }
    for [holder, at, target, within] in pointers.as_chunks::<POINTER>().0 {
        // SAFETY: both are new objects of the list, and the map says where the pointer is.
        unsafe {
            let (holder, target) = (object(place(*holder).read()), object(place(*target).read()));
            let field = holder.add(*at as usize);
            let _ = write_barrier(holder, field.as_ptr(), target.as_ptr());
            field.cast::<*mut u8>().write(target.as_ptr().add(*within as usize));
        }
    }
    drop(alive);
    // SAFETY: a constant has an object, and nothing allocated since the list lost its handle.
    Ok(object(unsafe { place(0).read() }))
}

unsafe extern "C" fn constant_copy(constant: *mut u8, map: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_constant_copy`.
    unsafe {
        let map = object(map).cast::<Array>().as_ref();
        let length = usize::try_from(map.length).unwrap_or(0);
        or_throw(copy(object(constant), std::slice::from_raw_parts(map.elements.cast(), length)), memory_error)
    }
}

throwing! {
    /// The objects of a constant made again in the heap, by its map.
    fn rt_constant_copy(constant: *mut u8, map: *mut u8) -> *mut u8 = constant_copy;
}

pub(crate) fn constant_entry_points() -> [EntryPoint; 1] {
    named![rt_constant_copy]
}
