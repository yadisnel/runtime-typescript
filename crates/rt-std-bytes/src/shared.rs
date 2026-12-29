//! What the engine receives, without a copy (024 FR-003, D-082): it reads into the elements of an array of the heap, and
//! that array is the one of the `Bytes`. The collector frees it when the last `Bytes` that has it dies, in the heap or
//! with the arena it was in.
#![expect(
    unsafe_code,
    reason = "the memory of the collector as a buffer of the engine, in the module that D-082 allows"
)]

use std::ptr::NonNull;
use std::rc::Rc;

use rt_abi::alloc::new_array;
use rt_abi::bytes::{resize, room_of};
#[cfg(target_os = "linux")]
use rt_engine::engine::core::{deleter::make_deleter, temporary_buffer::TemporaryBuffer};
use rt_gc::header::{Flags, Region};
use rt_gc::object::{header, kind, set_header};
use rt_gc::{Heap, OutOfMemory, RootHandle};

/// Room for the bytes that a socket or a file is going to give.
#[derive(Debug)]
pub struct Incoming {
    /// The array, which the engine keeps too while it has the buffer.
    array: Rc<RootHandle>,
}

impl Incoming {
    /// Room for `bytes` bytes.
    ///
    /// # Errors
    ///
    /// [`OutOfMemory`] when the core has no room.
    pub fn with_room(bytes: usize) -> Result<Self, OutOfMemory> {
        let capacity = i64::try_from(bytes).map_err(|_| OutOfMemory { size: bytes })?;
        let array = new_array(kind::ARRAY, (kind::RAW, 1), capacity, Region::Heap)?;
        Ok(Self { array: Rc::new(Heap::root(array)) })
    }

    /// The room, for a read that ends before anything else uses it.
    ///
    /// # Panics
    ///
    /// When the engine has it.
    pub fn room(&mut self) -> &mut [u8] {
        // SAFETY: a live array of bytes that nothing else uses, as `own` checks, for as long as the borrow of `self`.
        unsafe { room_of(self.own()) }
    }

    /// The room, for a read of the engine, which has it until the buffer and what shares it drop.
    ///
    /// # Panics
    ///
    /// When the engine has it already.
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn lend(&mut self) -> TemporaryBuffer<u8> {
        let (first, size) = (self.room().as_mut_ptr(), self.room().len());
        let kept = Rc::clone(&self.array);
        // SAFETY: the collector does not move the room, and the deleter keeps its array alive.
        unsafe { TemporaryBuffer::with_deleter(first, size, make_deleter(move || drop(kept))) }
    }

    /// The array with the first `length` bytes, which nothing writes from now on. Whoever takes it keeps it alive.
    ///
    /// # Panics
    ///
    /// When the engine still has the buffer, or there is no room for `length` bytes.
    #[must_use]
    pub fn received(self, length: usize) -> NonNull<u8> {
        let array = self.own();
        // SAFETY: a live array of bytes that nothing else uses, as `own` checks.
        unsafe {
            assert!(length <= room_of(array).len(), "rt: more bytes than the buffer has room for");
            resize(array, i64::try_from(length).unwrap_or(i64::MAX));
            set_header(array, header(array).with(Flags::FROZEN));
        }
        array
    }

    /// The array, when the engine does not have it.
    fn own(&self) -> NonNull<u8> {
        assert_eq!(Rc::strong_count(&self.array), 1, "rt: the engine still has the buffer");
        self.array.object()
    }
}
