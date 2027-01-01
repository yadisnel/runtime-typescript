//! `structuredClone`: the copy of a value and of everything it reaches, by what the table of types says of
//! each place. An object that is reached twice has one copy, so a cycle stays a cycle.
//!
//! The copies are in the heap, whatever the region of the originals. A string and a `bigint` never change: those of the
//! heap and of read-only memory are shared, and the others are copied.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::collections::HashMap;
use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::{Header, Region};
use rt_gc::object::{header, is_object, kind};
use rt_gc::type_info::{AMBIGUOUS, HELD_BIGINT, HELD_CLOSURE, HELD_POINTER};
use rt_gc::{Heap, OutOfMemory, TypeInfo};

use crate::alloc::{allocate, grow, mark_alike, new_array};
use crate::array::Array;
use crate::dynamic::{alignment, held_at, set_table, table_size};
use crate::entry::{EntryPoint, named, object, thrown};
use crate::error::{ErrorClass, fields_of};
use crate::fail::{error, string_error};
use crate::string_object::{MakeError, bytes, from_wtf8};
use crate::unwind::throwing;

/// The elements of an array of objects.
pub(crate) const OBJECTS: (u32, u32) = (kind::POINTER, 8);
/// The bytes of a `bigint` before its limbs, where their number is, and those of a limb.
pub(crate) const LIMBS_OFFSET: usize = 16;
pub(crate) const LIMB_COUNT: usize = 12;
pub(crate) const LIMB: usize = 8;

/// Why a value has no copy.
pub(crate) enum Failure {
    /// It has something that cannot be copied, which this names.
    Kind(&'static str),
    /// A string or an object was not made.
    Made(MakeError),
}

impl From<MakeError> for Failure {
    fn from(failure: MakeError) -> Self {
        Self::Made(failure)
    }
}

impl From<OutOfMemory> for Failure {
    fn from(failure: OutOfMemory) -> Self {
        Self::Made(failure.into())
    }
}

/// What the objects of a type have.
pub(crate) enum Parts {
    /// The pointers of an object of the runtime, all of them exact.
    Pointers(&'static [u32]),
    /// The offset of each field and how it is held.
    Fields(&'static [u32]),
    /// How each element is held.
    Elements(u32),
}

/// What the objects of the type `id` have.
pub(crate) fn parts(id: u32) -> Result<Parts, Failure> {
    if id == kind::DYNAMIC {
        return Ok(Parts::Pointers(TypeInfo::of(id).pointer_offsets));
    }
    if let Some(fields) = fields_of(id) {
        return Ok(Parts::Fields(fields));
    }
    match TypeInfo::places(id) {
        [0, fields @ ..] => Ok(Parts::Fields(fields)),
        [_, held, ..] => Ok(Parts::Elements(*held)),
        _ => Err(Failure::Kind(match id {
            kind::SYMBOL => "a symbol",
            kind::WEAK_CELL => "a weak reference",
            _ => "a promise or a generator",
        })),
    }
}

/// The copies made so far.
#[derive(Default)]
struct Copies {
    /// The copy of each object, by the address of the original.
    known: HashMap<usize, NonNull<u8>>,
    /// The originals whose copies have no pointers yet, with those copies.
    open: Vec<(NonNull<u8>, NonNull<u8>)>,
    /// The copies of objects with fields.
    with_fields: Vec<NonNull<u8>>,
}

impl Copies {
    /// The copy of `from`, which the caller must make reachable before the next one: its pointers are null until
    /// [`Self::fill`].
    ///
    /// # Safety
    ///
    /// `from` is a live object.
    unsafe fn reached(&mut self, from: NonNull<u8>) -> Result<NonNull<u8>, Failure> {
        // SAFETY: the caller's contract.
        let head = unsafe { header(from) };
        let id = head.type_id();
        let is_shared = matches!(head.region(), Region::Heap | Region::ReadOnly);
        // The only bytes without a type that a field holds are the trace of an error, which is in the heap.
        if id == kind::RAW || (is_shared && matches!(id, kind::STRING | kind::BIGINT)) {
            return Ok(from);
        }
        if let Some(copy) = self.known.get(&from.addr().get()) {
            return Ok(*copy);
        }
        // SAFETY: a live object of that type.
        let copy = unsafe {
            match id {
                kind::STRING => from_wtf8(bytes(from), Region::Heap)?,
                kind::BIGINT => bigint(from)?,
                _ => self.unfilled(from, id)?,
            }
        };
        self.known.insert(from.addr().get(), copy);
        Ok(copy)
    }

    /// A copy of `from`, of the type `id`, whose pointers are null.
    ///
    /// # Safety
    ///
    /// `from` is a live object of that type.
    unsafe fn unfilled(&mut self, from: NonNull<u8>, id: u32) -> Result<NonNull<u8>, Failure> {
        // SAFETY: the caller's contract.
        let copy = unsafe {
            match parts(id)? {
                Parts::Elements(_) => array(from, id)?,
                Parts::Fields(_) | Parts::Pointers(_) => {
                    let TypeInfo { size, pointer_offsets } = TypeInfo::of(id);
                    let copy = allocate(id, size as usize, Region::Heap)?;
                    let fields = size as usize - size_of::<Header>();
                    copy.add(size_of::<Header>()).copy_from_nonoverlapping(from.add(size_of::<Header>()), fields);
                    forget(copy, pointer_offsets);
                    if id >= kind::FIRST_PROGRAM {
                        self.with_fields.push(copy);
                    }
                    copy
                }
            }
        };
        self.open.push((from, copy));
        Ok(copy)
    }

    /// Gives `to`, the copy of `from`, the copies of what `from` points to.
    ///
    /// # Safety
    ///
    /// Both are live, and `to` is reachable.
    unsafe fn fill(&mut self, from: NonNull<u8>, to: NonNull<u8>) -> Result<(), Failure> {
        // SAFETY: the caller's contract; the places are those of the type of both.
        unsafe {
            let id = header(from).type_id();
            match parts(id)? {
                Parts::Pointers(offsets) => {
                    for offset in offsets {
                        let at = *offset as usize;
                        self.place(to, (from.add(at), to.add(at)), HELD_POINTER)?;
                    }
                    if id == kind::DYNAMIC { copy_table(from, to) } else { Ok(()) }
                }
                Parts::Fields(fields) => {
                    for field in fields.as_chunks::<2>().0 {
                        let at = field[0] as usize;
                        self.place(to, (from.add(at), to.add(at)), field[1])?;
                    }
                    Ok(())
                }
                Parts::Elements(held) => self.fill_array(from, to, held),
            }
        }
    }

    /// [`Self::fill`] for an array whose elements are held as `held` says.
    ///
    /// # Safety
    ///
    /// As there.
    unsafe fn fill_array(&mut self, from: NonNull<u8>, to: NonNull<u8>, held: u32) -> Result<(), Failure> {
        // SAFETY: the caller's contract; the copy has the length and the elements of the original.
        unsafe {
            let array = from.cast::<Array>().as_ref();
            let Some(buffer) = array.buffer().map(|buffer| buffer.as_ref()) else { return Ok(()) };
            if buffer.elem_type == kind::RAW {
                return Ok(());
            }
            let copied = to.cast::<Array>().as_ref().elements;
            for at in 0..usize::try_from(array.length).unwrap_or(0) {
                let offset = at * buffer.elem_size as usize;
                let places = (NonNull::new(array.elements.add(offset)), NonNull::new(copied.add(offset)));
                if let (Some(old), Some(new)) = places {
                    self.place(to, (old, new), held)?;
                }
            }
            Ok(())
        }
    }

    /// Gives the place `new` of `owner` the copy of the value that `old` has, both held as `held` says.
    ///
    /// # Safety
    ///
    /// Two places held so, the first one of a live object and the second one of its copy, which is reachable.
    unsafe fn place(
        &mut self,
        owner: NonNull<u8>,
        (old, new): (NonNull<u8>, NonNull<u8>),
        held: u32,
    ) -> Result<(), Failure> {
        // SAFETY: the caller's contract; a pointer is aligned to 8.
        unsafe {
            let Ok((at, way)) = held_at(old.as_ptr(), held) else { return Ok(()) };
            let (old, new) = (old.add(at), new.add(at));
            match way {
                HELD_POINTER | HELD_BIGINT => {
                    let value = old.cast::<*mut u8>().read();
                    let copy = match NonNull::new(value).filter(|value| is_object(value.addr().get())) {
                        Some(value) => self.reached(value)?.as_ptr(),
                        None => value,
                    };
                    let _ = write_barrier(owner, new.as_ptr(), copy);
                    new.cast::<*mut u8>().write(copy);
                }
                // An optional field that is not there has no code.
                HELD_CLOSURE if old.cast::<usize>().read() == 0 => {}
                HELD_CLOSURE => return Err(Failure::Kind("a function")),
                // A word that may be a pointer was made null. These ways take as many bytes as their alignment.
                0 => return Err(Failure::Kind("a value whose type is not known")),
                _ => new.copy_from_nonoverlapping(old, alignment(way)),
            }
            Ok(())
        }
    }
}

/// Makes the pointers of `copy` null.
///
/// # Safety
///
/// `copy` has room for a pointer at each offset.
unsafe fn forget(copy: NonNull<u8>, offsets: &[u32]) {
    for offset in offsets {
        // SAFETY: the caller's contract.
        unsafe { copy.add((offset & !AMBIGUOUS) as usize).cast::<usize>().write(0) };
    }
}

/// A copy of an array of the type `id`, the pointers of its elements null. It keeps the capacity, which is the
/// `maxByteLength` of an `ArrayBuffer`.
///
/// # Safety
///
/// `from` is a live array.
unsafe fn array(from: NonNull<u8>, id: u32) -> Result<NonNull<u8>, OutOfMemory> {
    // SAFETY: the caller's contract; the copy has room for the elements of the original.
    unsafe {
        let from = from.cast::<Array>().as_ref();
        let Some(buffer) = from.buffer().map(|buffer| buffer.as_ref()) else {
            return new_array(id, OBJECTS, 0, Region::Heap);
        };
        let copy = new_array(id, (buffer.elem_type, buffer.elem_size), from.capacity, Region::Heap)?;
        let made = copy.cast::<Array>().as_mut();
        let (count, size) = (usize::try_from(from.length).unwrap_or(0), buffer.elem_size as usize);
        made.elements.copy_from_nonoverlapping(from.elements, count * size);
        from.buffer().zip(made.buffer()).inspect(|(old, new)| mark_alike(*old, *new));
        if buffer.elem_type != kind::RAW {
            let offsets = TypeInfo::of(buffer.elem_type).pointer_offsets;
            (0..count).filter_map(|at| NonNull::new(made.elements.add(at * size))).for_each(|at| forget(at, offsets));
        }
        made.length = from.length;
        Ok(copy)
    }
}

/// A copy of a `bigint` that is not inline.
///
/// # Safety
///
/// `from` is a live one.
unsafe fn bigint(from: NonNull<u8>) -> Result<NonNull<u8>, OutOfMemory> {
    // SAFETY: the caller's contract; the copy has room for the same limbs.
    unsafe {
        let limbs = from.add(LIMB_COUNT).cast::<u32>().read() as usize;
        let size = LIMBS_OFFSET + limbs * LIMB;
        let copy = allocate(kind::BIGINT, size, Region::Heap)?;
        let fields = size - size_of::<Header>();
        copy.add(size_of::<Header>()).copy_from_nonoverlapping(from.add(size_of::<Header>()), fields);
        Ok(copy)
    }
}

/// Gives `to`, the copy of an object with any keys, a table of its own: [`Copies::reached`] shares the bytes without a
/// type.
///
/// # Safety
///
/// Two live objects with any keys, the second one reachable and with the table of the first one.
unsafe fn copy_table(from: NonNull<u8>, to: NonNull<u8>) -> Result<(), Failure> {
    // SAFETY: the caller's contract; the copy has the size of the table.
    unsafe {
        let Some((table, size)) = table_size(from) else { return Ok(()) };
        let copy = allocate(kind::RAW, size, Region::Heap)?;
        let fields = size - size_of::<Header>();
        copy.add(size_of::<Header>()).copy_from_nonoverlapping(table.add(size_of::<Header>()), fields);
        set_table(to, copy);
        Ok(())
    }
}

/// The copy of `list`, an array, with that of everything it reaches. The copies of the objects with fields go to
/// `made`.
///
/// # Safety
///
/// Two live arrays that the caller keeps alive, the second one of objects and of the heap.
unsafe fn copy(list: NonNull<u8>, made: NonNull<u8>) -> Result<NonNull<u8>, Failure> {
    let mut copies = Copies::default();
    // SAFETY: the caller's contract. Each copy is stored in one that `first` reaches before the next one is made.
    unsafe {
        let first = copies.reached(list)?;
        let _alive = Heap::root(first);
        while let Some((from, to)) = copies.open.pop() {
            copies.fill(from, to)?;
        }
        let count = i64::try_from(copies.with_fields.len()).unwrap_or(i64::MAX);
        grow(made, OBJECTS, count)?;
        let array = made.cast::<Array>().as_mut();
        for (at, copy) in copies.with_fields.iter().enumerate() {
            let place = array.elements.cast::<std::ffi::c_void>().cast::<*mut u8>().add(at);
            let _ = write_barrier(made, place.cast_const().cast(), copy.as_ptr());
            place.write(copy.as_ptr());
        }
        array.length = count;
        Ok(first)
    }
}

unsafe extern "C" fn clone_list(made: *mut u8, list: *mut u8) -> *mut u8 {
    // SAFETY: the contract of `rt_clone_list`: the caller keeps both arrays alive.
    match unsafe { copy(object(list), object(made)) } {
        Ok(copy) => copy.as_ptr(),
        Err(Failure::Made(failure)) => thrown(string_error(failure)),
        Err(Failure::Kind(what)) => {
            thrown(error(ErrorClass::Type, "ERR_NOT_CLONEABLE", &format!("structuredClone cannot copy {what}")))
        }
    }
}

throwing! {
    /// A copy of the array `list` and of everything it reaches, in the heap. The copies of the objects with fields are
    /// added to `made`, an empty array of objects of the heap. A function, a promise, a symbol or a weak reference
    /// throws a `TypeError` with code `ERR_NOT_CLONEABLE`.
    fn rt_clone_list(made: *mut u8, list: *mut u8) -> *mut u8 = clone_list;
}

/// The functions of this module.
pub(crate) fn clone_entry_points() -> impl Iterator<Item = EntryPoint> {
    named![rt_clone_list].into_iter()
}
