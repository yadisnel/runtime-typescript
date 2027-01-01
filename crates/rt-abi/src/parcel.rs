//! What goes from one core to another: the copy of a value and of everything it reaches, out of any heap, and
//! the value that another core makes of it. An object that is reached twice is one object there too, so a cycle stays a
//! cycle. The compiler has checked that every value has a copy: of a function, its code and what it captured.
//!
//! # Safety
//!
//! As in [`crate::entry`].

pub(crate) mod key;

use std::collections::HashMap;
use std::ops::{Deref, DerefMut, Range};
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
#[derive(Clone, Copy, Debug)]
enum Body {
    Text,
    /// Everything after the header, the pointers null.
    Bytes,
    /// The elements, the pointers null.
    Elements {
        element: (u32, u32),
        length: i64,
        capacity: i64,
        /// Whether the memory with the elements is erased when it is freed.
        is_secret: bool,
    },
    /// An array that never had an element.
    NoElements,
}

/// What the objects of a parcel have. The memory that held a secret is erased when it is freed.
#[derive(Debug)]
struct Bytes {
    list: Vec<u8>,
    has_secret: bool,
}

impl Bytes {
    /// Adds `bytes`, and gives their part.
    fn keep(&mut self, bytes: &[u8]) -> Part {
        let start = self.list.len();
        if self.list.capacity() - start < bytes.len() {
            // A list that grows by itself leaves its old memory as it was.
            let mut longer = Vec::with_capacity((start + bytes.len()).max(2 * self.list.capacity()));
            longer.extend_from_slice(&self.list);
            self.erase();
            self.list = longer;
        }
        self.list.extend_from_slice(bytes);
        start..self.list.len()
    }

    fn erase(&mut self) {
        if self.has_secret {
            self.list.fill(0);
            // The compiler takes the zeros as read, so it cannot leave them out.
            std::hint::black_box(&mut self.list);
        }
    }
}

impl Drop for Bytes {
    fn drop(&mut self) {
        self.erase();
    }
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.list
    }
}

impl DerefMut for Bytes {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.list
    }
}

/// The places of a part of a list of the parcel.
type Part = Range<usize>;

#[derive(Debug)]
struct Packed {
    id: u32,
    body: Body,
    /// What the body has, in the bytes of the parcel.
    bytes: Part,
    /// Its pointers, in the links of the parcel.
    links: Part,
    /// The hash table of an object with many keys, after its header, in the bytes of the parcel.
    table: Option<Part>,
}

/// A value out of any heap. What its objects have is in lists of the parcel and not of each one, since the core that
/// takes it gives the memory back to the one that made it.
#[derive(Debug)]
pub struct Parcel {
    first: Target,
    objects: Vec<Packed>,
    links: Vec<Link>,
    bytes: Bytes,
}

/// What the lists of a parcel have room for from the first object: what most calls to another core take.
const OBJECTS_AT_FIRST: usize = 4;
const BYTES_AT_FIRST: usize = 256;

/// The objects that are looked for one by one, which takes less than the hash of their addresses.
const FEW: usize = 16;

/// The objects packed so far.
struct Packing {
    /// Whether the objects of read-only memory go in the parcel too, by what they are and not by their address.
    is_whole: bool,
    /// The place of each object, by its address, once there are more than [`FEW`].
    known: HashMap<usize, usize>,
    /// The objects that have a place, in its order.
    found: Vec<NonNull<u8>>,
    links: Vec<Link>,
    bytes: Bytes,
}

impl Packing {
    fn new(is_whole: bool) -> Self {
        Self {
            is_whole,
            known: HashMap::new(),
            found: Vec::with_capacity(OBJECTS_AT_FIRST),
            links: Vec::with_capacity(OBJECTS_AT_FIRST),
            bytes: Bytes { list: Vec::with_capacity(BYTES_AT_FIRST), has_secret: false },
        }
    }

    /// # Safety
    ///
    /// As for [`Parcel::pack`].
    unsafe fn parcel(mut self, object: NonNull<u8>) -> Result<Parcel, Failure> {
        // SAFETY: the caller's contract.
        let first = unsafe { self.target(object) };
        let mut objects = Vec::with_capacity(OBJECTS_AT_FIRST);
        while let Some(object) = self.found.get(objects.len()).copied() {
            // SAFETY: a live object reached one does.
            objects.push(unsafe { self.pack(object) }?);
        }
        Ok(Parcel { first, objects, links: self.links, bytes: self.bytes })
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
        Target::Packed(self.place(object))
    }

    /// The place of `object`, a new one when it had none.
    fn place(&mut self, object: NonNull<u8>) -> usize {
        let next = self.found.len();
        let known = if next < FEW {
            self.found.iter().position(|found| *found == object)
        } else {
            if self.known.is_empty() {
                self.known.extend(self.found.iter().zip(0..).map(|(found, place)| (found.addr().get(), place)));
            }
            self.known.get(&object.addr().get()).copied()
        };
        known.unwrap_or_else(|| {
            self.found.push(object);
            if next >= FEW {
                self.known.insert(object.addr().get(), next);
            }
            next
        })
    }

    /// # Safety
    ///
    /// `object` is live, as everything it reaches.
    unsafe fn pack(&mut self, object: NonNull<u8>) -> Result<Packed, Failure> {
        // SAFETY: the caller's contract; the sizes are those of the type of the object.
        unsafe {
            let id = header(object).type_id();
            let plain = |body, bytes| Packed { id, body, bytes, links: 0..0, table: None };
            match id {
                kind::STRING => return Ok(plain(Body::Text, self.bytes.keep(bytes(object)))),
                kind::BIGINT => {
                    let limbs = object.add(LIMB_COUNT).cast::<u32>().read() as usize;
                    return Ok(plain(Body::Bytes, self.bytes.keep(after_header(object, LIMBS_OFFSET + limbs * LIMB))));
                }
                _ => {}
            }
            match parts(id)? {
                Parts::Elements(held) => self.pack_array(object, id, held),
                Parts::Pointers(offsets) => {
                    let places = offsets.iter().map(|offset| [*offset, HELD_POINTER]);
                    let mut packed = self.pack_fields(object, id, places)?;
                    if id == kind::DYNAMIC {
                        packed.table =
                            table_size(object).map(|(table, size)| self.bytes.keep(after_header(table, size)));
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
            let bytes = self.bytes.keep(after_header(object, TypeInfo::of(id).size as usize));
            clear(&mut self.bytes[bytes.clone()], TypeInfo::of(id).pointer_offsets, size_of::<Header>());
            let links = self.links.len();
            for [at, held] in places {
                let at = at as usize;
                self.link(object.add(at), held, at - size_of::<Header>(), bytes.start)?;
            }
            Ok(Packed { id, body: Body::Bytes, bytes, links: links..self.links.len(), table: None })
        }
    }

    /// # Safety
    ///
    /// As for [`Self::pack`].
    unsafe fn pack_array(&mut self, object: NonNull<u8>, id: u32, held: u32) -> Result<Packed, Failure> {
        // SAFETY: the caller's contract; the buffer has `length` elements of its size.
        unsafe {
            let array = object.cast::<Array>().as_ref();
            let Some(held_in) = array.buffer() else {
                return Ok(Packed { id, body: Body::NoElements, bytes: 0..0, links: 0..0, table: None });
            };
            let (buffer, is_secret) = (held_in.as_ref(), Heap::is_secret(held_in.cast()));
            self.bytes.has_secret |= is_secret;
            let (count, size) = (usize::try_from(array.length).unwrap_or(0), buffer.elem_size as usize);
            let elements = NonNull::new(array.elements).filter(|_| count * size > 0);
            let bytes = elements
                .map_or(0..0, |first| self.bytes.keep(NonNull::slice_from_raw_parts(first, count * size).as_ref()));
            let links = self.links.len();
            if let Some(first) = elements.filter(|_| buffer.elem_type != kind::RAW) {
                let offsets = TypeInfo::of(buffer.elem_type).pointer_offsets;
                for at in (0..count).map(|place| place * size) {
                    clear(&mut self.bytes[bytes.start + at..][..size], offsets, 0);
                    self.link(first.add(at), held, at, bytes.start)?;
                }
            }
            let element = (buffer.elem_type, buffer.elem_size);
            let body = Body::Elements { element, length: array.length, capacity: array.capacity, is_secret };
            Ok(Packed { id, body, bytes, links: links..self.links.len(), table: None })
        }
    }

    /// Notes what the value at `place`, held as `held` says, points to; `at` is its offset in the bytes of
    /// the object, which begin at `start` of those of the parcel.
    ///
    /// # Safety
    ///
    /// `place` is one of a live object and holds a value so.
    unsafe fn link(&mut self, place: NonNull<u8>, held: u32, at: usize, start: usize) -> Result<(), Failure> {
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
                    self.bytes[start + at..][..alignment(way)].copy_from_slice(value.as_ref());
                    return Ok(());
                }
            };
            let word = from.cast::<*mut u8>().read();
            match NonNull::new(word).filter(|word| is_object(word.addr().get())) {
                // The trace of an error, which has the addresses of the calls of its core.
                Some(object) if header(object).type_id() == kind::RAW => {}
                Some(object) => {
                    let target = self.target(object);
                    self.links.push((at, target));
                }
                None => self.bytes[start + at..][..size_of::<usize>()].copy_from_slice(&word.addr().to_ne_bytes()),
            }
            Ok(())
        }
    }
}

/// The bytes of an object of `size` bytes after its header.
///
/// # Safety
///
/// `object` is a live one of that size, which nothing changes while the bytes are used.
unsafe fn after_header<'a>(object: NonNull<u8>, size: usize) -> &'a [u8] {
    // SAFETY: the caller's contract.
    unsafe {
        let first = object.add(size_of::<Header>());
        NonNull::slice_from_raw_parts(first, size - size_of::<Header>()).as_ref()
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
        unsafe { Packing::new(false).parcel(object) }
    }

    /// The value in the heap of the current core, and the objects with fields that it reaches.
    pub(crate) fn unpack(&self) -> Result<(NonNull<u8>, Vec<NonNull<u8>>), Failure> {
        // Every object is made before any points to another, so each one needs a root until then.
        let mut roots = Vec::with_capacity(self.objects.len());
        let mut made = Vec::with_capacity(self.objects.len());
        for packed in &self.objects {
            let object = packed.make(&self.bytes)?;
            roots.push(Heap::root(object));
            made.push(object);
        }
        for (packed, object) in self.objects.iter().zip(&made) {
            // SAFETY: a new object of this parcel, which has a place at the offset of each link.
            unsafe { packed.point(*object, &made, self)? };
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
        self.id >= kind::FIRST_PROGRAM && matches!(self.body, Body::Bytes)
    }

    /// The object, its pointers null. `all` are the bytes of its parcel.
    fn make(&self, all: &[u8]) -> Result<NonNull<u8>, Failure> {
        let bytes = &all[self.bytes.clone()];
        Ok(match self.body {
            Body::Text => from_wtf8(bytes, Region::Heap)?,
            Body::Bytes => with_bytes(self.id, bytes)?,
            Body::NoElements => new_array(self.id, OBJECTS, 0, Region::Heap)?,
            Body::Elements { element, length, capacity, is_secret } => {
                let object = new_array(self.id, element, capacity, Region::Heap)?;
                // SAFETY: a new array with room for its elements.
                unsafe {
                    let array = object.cast::<Array>().as_mut();
                    if !bytes.is_empty() {
                        array.elements.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                    }
                    array.length = length;
                    if let Some(buffer) = array.buffer().filter(|_| is_secret) {
                        Heap::mark_secret(buffer.cast());
                    }
                }
                object
            }
        })
    }

    /// Gives `object`, made of this one of `parcel`, its pointers.
    ///
    /// # Safety
    ///
    /// Every object of `made` is live, and `object` is the one that [`Self::make`] gave.
    unsafe fn point(&self, object: NonNull<u8>, made: &[NonNull<u8>], parcel: &Parcel) -> Result<(), Failure> {
        // SAFETY: the caller's contract; the offset of each link is one of a pointer.
        unsafe {
            let first = match self.body {
                Body::Elements { .. } => NonNull::new(object.cast::<Array>().as_ref().elements),
                _ => Some(object.add(size_of::<Header>())),
            };
            for (at, target) in &parcel.links[self.links.clone()] {
                let Some(place) = first.map(|first| first.add(*at)) else { continue };
                let held = address(*target, made).as_ptr();
                let _ = write_barrier(object, place.as_ptr(), held);
                place.cast::<*mut u8>().write(held);
            }
            if let Some(table) = self.table.clone() {
                set_table(object, with_bytes(kind::RAW, &parcel.bytes[table])?);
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
