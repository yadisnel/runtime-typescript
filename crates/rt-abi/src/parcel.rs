//! What goes from one core to another (030 FR-002): the copy of a value and of everything it reaches, out of any heap, and
//! the value that another core makes of it. An object that is reached twice is one object there too, so a cycle stays a
//! cycle. The compiler has checked that every value has a copy: of a function, its code and what it captured.
//!
//! # Safety
//!
//! As in [`crate::entry`].

pub(crate) mod key;

use std::collections::HashMap;
use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::{Header, Region};
use rt_gc::object::{header, is_object, kind};
use rt_gc::type_info::{AMBIGUOUS, HELD_BIGINT, HELD_CLOSURE, HELD_POINTER};
use rt_gc::{Heap, OutOfMemory, TypeInfo};

use crate::alloc::{allocate, new_array};
use crate::array::Array;
use crate::clone_entry::{Failure, LIMB, LIMB_COUNT, LIMBS_OFFSET, OBJECTS, Parts, parts};
use crate::dynamic::{alignment, held_at, set_table, table_size};
use crate::string_object::{bytes, from_wtf8};

/// The bytes of the code pointer of a closure, before what it captured.
const CODE: usize = 8;

/// What a word of a parcel points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// Another object of the parcel.
    Packed(usize),
    /// An object of read-only memory, which every core sees.
    Shared(usize),
}

/// A word of an object that points to another one, by its offset in the bytes of the object.
type Link = (usize, Target);

/// What an object has.
#[derive(Debug)]
enum Body {
    Text(Box<[u8]>),
    /// Everything after the header, the pointers null.
    Bytes(Box<[u8]>),
    /// The elements, the pointers null.
    Elements {
        element: (u32, u32),
        length: i64,
        capacity: i64,
        bytes: Box<[u8]>,
    },
    /// An array that never had an element.
    NoElements,
}

#[derive(Debug)]
struct Packed {
    id: u32,
    body: Body,
    links: Vec<Link>,
    /// The hash table of an object with many keys, after its header.
    table: Option<Box<[u8]>>,
}

/// A value out of any heap.
#[derive(Debug)]
pub struct Parcel {
    first: Target,
    objects: Vec<Packed>,
}

/// The objects packed so far.
#[derive(Default)]
struct Packing {
    /// Whether the objects of read-only memory go in the parcel too, by what they are and not by their address.
    is_whole: bool,
    /// The place of each object, by its address.
    known: HashMap<usize, usize>,
    /// The objects that have a place, in its order.
    found: Vec<NonNull<u8>>,
}

impl Packing {
    /// # Safety
    ///
    /// As for [`Parcel::pack`].
    unsafe fn parcel(mut self, object: NonNull<u8>) -> Result<Parcel, Failure> {
        // SAFETY: the caller's contract.
        let first = unsafe { self.target(object) };
        let mut objects = Vec::new();
        while let Some(object) = self.found.get(objects.len()).copied() {
            // SAFETY: a live object reached one does.
            objects.push(unsafe { self.pack(object) }?);
        }
        Ok(Parcel { first, objects })
    }

    /// What a word with the address of `object` becomes.
    ///
    /// # Safety
    ///
    /// `object` is live.
    unsafe fn target(&mut self, object: NonNull<u8>) -> Target {
        // SAFETY: the caller's contract.
        if !self.is_whole && unsafe { header(object) }.region() == Region::ReadOnly {
            return Target::Shared(object.as_ptr().expose_provenance());
        }
        let next = self.found.len();
        let place = *self.known.entry(object.addr().get()).or_insert(next);
        if place == next {
            self.found.push(object);
        }
        Target::Packed(place)
    }

    /// # Safety
    ///
    /// `object` is live, as everything it reaches.
    unsafe fn pack(&mut self, object: NonNull<u8>) -> Result<Packed, Failure> {
        // SAFETY: the caller's contract; the sizes are those of the type of the object.
        unsafe {
            let id = header(object).type_id();
            let plain = |body| Packed { id, body, links: Vec::new(), table: None };
            match id {
                kind::STRING => return Ok(plain(Body::Text(bytes(object).into()))),
                kind::BIGINT => {
                    let limbs = object.add(LIMB_COUNT).cast::<u32>().read() as usize;
                    return Ok(plain(Body::Bytes(after_header(object, LIMBS_OFFSET + limbs * LIMB))));
                }
                _ => {}
            }
            match parts(id)? {
                Parts::Elements(held) => self.pack_array(object, id, held),
                Parts::Pointers(offsets) => {
                    let places = offsets.iter().map(|offset| [*offset, HELD_POINTER]);
                    let mut packed = self.pack_fields(object, id, places)?;
                    if id == kind::DYNAMIC {
                        packed.table = table_size(object).map(|(table, size)| after_header(table, size));
                    }
                    Ok(packed)
                }
                Parts::Fields(fields) => self.pack_fields(object, id, fields.as_chunks::<2>().0.iter().copied()),
            }
        }
    }

    /// An object whose `places` have, each one, an offset and how the value there is held.
    ///
    /// # Safety
    ///
    /// As for [`Self::pack`].
    unsafe fn pack_fields(
        &mut self,
        object: NonNull<u8>,
        id: u32,
        places: impl Iterator<Item = [u32; 2]>,
    ) -> Result<Packed, Failure> {
        // SAFETY: the caller's contract.
        unsafe {
            let mut bytes = after_header(object, TypeInfo::of(id).size as usize);
            clear(&mut bytes, TypeInfo::of(id).pointer_offsets, size_of::<Header>());
            let mut links = Vec::new();
            for [at, held] in places {
                let at = at as usize;
                self.link(object.add(at), held, at - size_of::<Header>(), (&mut bytes, &mut links))?;
            }
            Ok(Packed { id, body: Body::Bytes(bytes), links, table: None })
        }
    }

    /// # Safety
    ///
    /// As for [`Self::pack`].
    unsafe fn pack_array(&mut self, object: NonNull<u8>, id: u32, held: u32) -> Result<Packed, Failure> {
        // SAFETY: the caller's contract; the buffer has `length` elements of its size.
        unsafe {
            let array = object.cast::<Array>().as_ref();
            let Some(buffer) = array.buffer().map(|buffer| buffer.as_ref()) else {
                return Ok(Packed { id, body: Body::NoElements, links: Vec::new(), table: None });
            };
            let (count, size) = (usize::try_from(array.length).unwrap_or(0), buffer.elem_size as usize);
            let elements = NonNull::new(array.elements).filter(|_| count * size > 0);
            let mut bytes: Box<[u8]> = elements
                .map_or_else(Box::default, |first| NonNull::slice_from_raw_parts(first, count * size).as_ref().into());
            let mut links = Vec::new();
            if let Some(first) = elements.filter(|_| buffer.elem_type != kind::RAW) {
                let offsets = TypeInfo::of(buffer.elem_type).pointer_offsets;
                for at in (0..count).map(|place| place * size) {
                    clear(&mut bytes[at..at + size], offsets, 0);
                    self.link(first.add(at), held, at, (&mut bytes, &mut links))?;
                }
            }
            let element = (buffer.elem_type, buffer.elem_size);
            let body = Body::Elements { element, length: array.length, capacity: array.capacity, bytes };
            Ok(Packed { id, body, links, table: None })
        }
    }

    /// Notes what the value at `place`, held as `held` says, points to; `at` is its offset in `bytes`.
    ///
    /// # Safety
    ///
    /// `place` is one of a live object and holds a value so.
    unsafe fn link(
        &mut self,
        place: NonNull<u8>,
        held: u32,
        at: usize,
        (bytes, links): (&mut [u8], &mut Vec<Link>),
    ) -> Result<(), Failure> {
        // SAFETY: the caller's contract; a pointer is aligned to 8.
        unsafe {
            let Ok((offset, way)) = held_at(place.as_ptr(), held) else { return Ok(()) };
            let (from, at) = (place.add(offset), at + offset);
            let (from, at) = match way {
                HELD_POINTER | HELD_BIGINT => (from, at),
                // What a function captured comes after its code.
                HELD_CLOSURE => (from.add(CODE), at + CODE),
                0 => return Err(Failure::Kind("a value whose type is not known")),
                // A word that may be a pointer was made null. These ways take as many bytes as their alignment.
                _ => {
                    let value = NonNull::slice_from_raw_parts(from, alignment(way));
                    bytes[at..at + alignment(way)].copy_from_slice(value.as_ref());
                    return Ok(());
                }
            };
            let word = from.cast::<*mut u8>().read();
            match NonNull::new(word).filter(|word| is_object(word.addr().get())) {
                // The trace of an error, which has the addresses of the calls of its core.
                Some(object) if header(object).type_id() == kind::RAW => {}
                Some(object) => links.push((at, self.target(object))),
                None => bytes[at..at + size_of::<usize>()].copy_from_slice(&word.addr().to_ne_bytes()),
            }
            Ok(())
        }
    }
}

/// The bytes of an object of `size` bytes after its header.
///
/// # Safety
///
/// `object` is a live one of that size.
unsafe fn after_header(object: NonNull<u8>, size: usize) -> Box<[u8]> {
    // SAFETY: the caller's contract.
    unsafe {
        let first = object.add(size_of::<Header>());
        NonNull::slice_from_raw_parts(first, size - size_of::<Header>()).as_ref().into()
    }
}

/// Makes the pointers at `offsets` of `bytes`, which start `before` bytes after the object does, null.
fn clear(bytes: &mut [u8], offsets: &[u32], before: usize) {
    for offset in offsets {
        let at = (offset & !AMBIGUOUS) as usize - before;
        bytes[at..at + size_of::<usize>()].fill(0);
    }
}

impl Parcel {
    /// The copy of `object` and of everything it reaches.
    ///
    /// # Safety
    ///
    /// `object` is live, as everything it reaches, and no compiled code runs until this ends.
    pub(crate) unsafe fn pack(object: NonNull<u8>) -> Result<Self, Failure> {
        // SAFETY: the caller's contract.
        unsafe { Packing::default().parcel(object) }
    }

    /// The value in the heap of the current core, and the objects with fields that it reaches.
    pub(crate) fn unpack(&self) -> Result<(NonNull<u8>, Vec<NonNull<u8>>), Failure> {
        // Every object is made before any points to another, so each one needs a root until then.
        let mut roots = Vec::with_capacity(self.objects.len());
        let mut made = Vec::with_capacity(self.objects.len());
        for packed in &self.objects {
            let object = packed.make()?;
            roots.push(Heap::root(object));
            made.push(object);
        }
        for (packed, object) in self.objects.iter().zip(&made) {
            // SAFETY: a new object of this parcel, which has a place at the offset of each link.
            unsafe { packed.point(*object, &made)? };
        }
        let with_fields = self.objects.iter().zip(&made);
        let with_fields = with_fields.filter(|(packed, _)| packed.has_fields()).map(|(_, object)| *object).collect();
        Ok((address(self.first, &made), with_fields))
    }
}

/// The object that `target` is among those `made`.
fn address(target: Target, made: &[NonNull<u8>]) -> NonNull<u8> {
    match target {
        Target::Packed(place) => made[place],
        Target::Shared(at) => {
            NonNull::new(std::ptr::with_exposed_provenance_mut(at)).expect("the address of an object")
        }
    }
}

impl Packed {
    /// Whether the object is of a class or of an object type of the program.
    fn has_fields(&self) -> bool {
        self.id >= kind::FIRST_PROGRAM && matches!(self.body, Body::Bytes(_))
    }

    /// The object, its pointers null.
    fn make(&self) -> Result<NonNull<u8>, Failure> {
        Ok(match &self.body {
            Body::Text(text) => from_wtf8(text, Region::Heap)?,
            Body::Bytes(bytes) => with_bytes(self.id, bytes)?,
            Body::NoElements => new_array(self.id, OBJECTS, 0, Region::Heap)?,
            Body::Elements { element, length, capacity, bytes } => {
                let object = new_array(self.id, *element, *capacity, Region::Heap)?;
                // SAFETY: a new array with room for its elements.
                unsafe {
                    let array = object.cast::<Array>().as_mut();
                    if !bytes.is_empty() {
                        array.elements.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                    }
                    array.length = *length;
                }
                object
            }
        })
    }

    /// Gives `object`, made of this one, its pointers.
    ///
    /// # Safety
    ///
    /// Every object of `made` is live, and `object` is the one that [`Self::make`] gave.
    unsafe fn point(&self, object: NonNull<u8>, made: &[NonNull<u8>]) -> Result<(), Failure> {
        // SAFETY: the caller's contract; the offset of each link is one of a pointer.
        unsafe {
            let first = match self.body {
                Body::Elements { .. } => NonNull::new(object.cast::<Array>().as_ref().elements),
                _ => Some(object.add(size_of::<Header>())),
            };
            for (at, target) in &self.links {
                let Some(place) = first.map(|first| first.add(*at)) else { continue };
                let held = address(*target, made).as_ptr();
                let _ = write_barrier(object, place.as_ptr(), held);
                place.cast::<*mut u8>().write(held);
            }
            if let Some(table) = &self.table {
                set_table(object, with_bytes(kind::RAW, table)?);
            }
            Ok(())
        }
    }
}

/// An object of the type `id` with `bytes` after its header.
fn with_bytes(id: u32, bytes: &[u8]) -> Result<NonNull<u8>, OutOfMemory> {
    let object = allocate(id, size_of::<Header>() + bytes.len(), Region::Heap)?;
    // SAFETY: a new object with room for them.
    unsafe { object.add(size_of::<Header>()).copy_from_nonoverlapping(NonNull::from(bytes).cast(), bytes.len()) };
    Ok(object)
}
