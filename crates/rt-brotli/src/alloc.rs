//! The memory interface of the imported code: slices that an allocator gives and takes back.

use std::ops::{Index, IndexMut, Range};

/// A block of memory read as a slice.
pub trait SliceWrapper<T> {
    /// Its elements.
    fn slice(&self) -> &[T];
}

/// A block of memory written as a slice.
pub trait SliceWrapperMut<T>: SliceWrapper<T> {
    /// Its elements.
    fn slice_mut(&mut self) -> &mut [T];
}

/// What an allocator gives; the default value is an empty block.
pub trait AllocatedSlice<T>:
    SliceWrapperMut<T> + Default + Index<usize, Output = T> + IndexMut<usize> + Index<Range<usize>, Output = [T]>
{
}

impl<T, S> AllocatedSlice<T> for S where
    S: SliceWrapperMut<T> + Default + Index<usize, Output = T> + IndexMut<usize> + Index<Range<usize>, Output = [T]>
{
}

/// Source of blocks of `T`.
pub trait Allocator<T> {
    /// The block it gives.
    type AllocatedMemory: AllocatedSlice<T>;
    /// A block of `len` elements, or a shorter one when there is no memory.
    fn alloc_cell(&mut self, len: usize) -> Self::AllocatedMemory;
    /// Takes a block back.
    fn free_cell(&mut self, data: Self::AllocatedMemory);
}

/// Memory of the global allocator.
#[derive(Default, Clone, Copy, Debug)]
pub struct StandardAlloc {}

/// A block of [`StandardAlloc`].
#[derive(Debug)]
pub struct WrapBox<T>(Box<[T]>);

impl<T> Default for WrapBox<T> {
    fn default() -> Self {
        Self(Box::default())
    }
}

impl<T> SliceWrapper<T> for WrapBox<T> {
    fn slice(&self) -> &[T] {
        &self.0
    }
}

impl<T> SliceWrapperMut<T> for WrapBox<T> {
    fn slice_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}

impl<T> Index<usize> for WrapBox<T> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        &self.0[index]
    }
}

impl<T> IndexMut<usize> for WrapBox<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.0[index]
    }
}

impl<T> Index<Range<usize>> for WrapBox<T> {
    type Output = [T];
    fn index(&self, index: Range<usize>) -> &[T] {
        &self.0[index]
    }
}

impl<T: Clone + Default> Allocator<T> for StandardAlloc {
    type AllocatedMemory = WrapBox<T>;
    fn alloc_cell(&mut self, len: usize) -> WrapBox<T> {
        WrapBox(vec![T::default(); len].into_boxed_slice())
    }
    fn free_cell(&mut self, _data: WrapBox<T>) {}
}
