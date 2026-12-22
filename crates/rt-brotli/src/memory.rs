//! Allocator types and checked allocation for Brotli.

pub use crate::alloc::{Allocator, SliceWrapper, SliceWrapperMut};

/// The allocator returned fewer elements than were requested.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AllocError;

impl core::fmt::Display for AllocError {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str("the allocator returned fewer elements than requested")
    }
}

impl std::error::Error for AllocError {}

// Convert the raw allocator's empty sentinel into an AllocError here.
pub(crate) fn try_alloc_cell<T, A: Allocator<T>>(alloc: &mut A, len: usize) -> Result<A::AllocatedMemory, AllocError> {
    if len == 0 {
        return Ok(alloc_default::<T, A>());
    }
    let memory = alloc.alloc_cell(len);
    if memory.slice().len() < len {
        // Hand a short buffer back so pooled allocators do not lose it.
        if !memory.slice().is_empty() {
            alloc.free_cell(memory);
        }
        return Err(AllocError);
    }
    Ok(memory)
}

pub(crate) fn alloc_default<T, A: Allocator<T>>() -> A::AllocatedMemory {
    A::AllocatedMemory::default()
}

#[cfg(test)]
mod tests {
    use super::{AllocError, Allocator, SliceWrapper, try_alloc_cell};
    use crate::alloc::{StandardAlloc, WrapBox};

    /// Gives at most the bytes it has left.
    struct Limited(usize);

    impl Allocator<u8> for Limited {
        type AllocatedMemory = WrapBox<u8>;

        fn alloc_cell(&mut self, len: usize) -> WrapBox<u8> {
            assert_ne!(len, 0);
            let given = len.min(self.0);
            self.0 -= given;
            StandardAlloc {}.alloc_cell(given)
        }

        fn free_cell(&mut self, memory: WrapBox<u8>) {
            self.0 += memory.slice().len();
        }
    }

    #[test]
    fn checked_allocation_handles_empty_requests_and_failures() {
        let mut alloc = Limited(4);
        assert!(try_alloc_cell(&mut alloc, 0).unwrap().slice().is_empty());
        assert_eq!(try_alloc_cell(&mut alloc, 5).err(), Some(AllocError));
        assert_eq!(alloc.0, 4, "a short block goes back");
        let memory = try_alloc_cell(&mut alloc, 4).unwrap();
        assert_eq!(memory.slice().len(), 4);
        assert_eq!(try_alloc_cell(&mut alloc, 4).err(), Some(AllocError));
        alloc.free_cell(memory);
    }
}
