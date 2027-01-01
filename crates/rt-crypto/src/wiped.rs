//! Lists of the heap that hold a secret or what gives it away.

use std::ops::{Deref, DerefMut};

/// A list whose memory is overwritten before it goes back to the allocator. A list that grows leaves a copy behind, so it
/// is made with all its room.
#[derive(Clone)]
pub(crate) struct Wiped<T: Copy + Default = u64>(pub(crate) Vec<T>);

impl Wiped<u64> {
    /// The number zero, with `len` limbs.
    pub(crate) fn zeros(len: usize) -> Self {
        Self(vec![0; len])
    }
}

impl<T: Copy + Default> Wiped<T> {
    /// The list itself, for a value that is no secret or whose new owner overwrites it.
    pub(crate) fn into_inner(mut self) -> Vec<T> {
        std::mem::take(&mut self.0)
    }
}

impl<T: Copy + Default> std::fmt::Debug for Wiped<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Wiped({})", self.0.len())
    }
}

impl<T: Copy + Default> Deref for Wiped<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T: Copy + Default> DerefMut for Wiped<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}

impl<T: Copy + Default> Drop for Wiped<T> {
    fn drop(&mut self) {
        // The whole room, because a list that was cut has the rest after its end.
        self.0.clear();
        self.0.resize(self.0.capacity(), T::default());
        std::hint::black_box(&self.0);
    }
}
