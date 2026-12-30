//! A list that is in its place while it is short, in place of `smallvec`.

use std::ops::{Deref, DerefMut};

/// A list of `T` that asks for memory only when it has more than `N`.
#[derive(Clone, Debug)]
pub struct SmallVec<T, const N: usize> {
    few: [T; N],
    /// How many of `few` are of the list, when it is there.
    len: usize,
    /// All of the list, when it does not fit in `few`.
    many: Vec<T>,
}

impl<T: Copy + Default, const N: usize> SmallVec<T, N> {
    /// An empty list.
    pub fn new() -> Self {
        SmallVec { few: [T::default(); N], len: 0, many: Vec::new() }
    }

    /// `len` times `value`.
    pub fn from_elem(value: T, len: usize) -> Self {
        let mut list = SmallVec::new();
        list.resize(len, value);
        list
    }

    /// Adds `value` at the end.
    pub fn push(&mut self, value: T) {
        self.resize(self.len() + 1, value);
    }

    /// Adds `values` at the end.
    pub fn extend_from_slice(&mut self, values: &[T]) {
        for value in values {
            self.push(*value);
        }
    }

    /// Leaves the first `len`, or adds `value` until there are as many.
    pub fn resize(&mut self, len: usize, value: T) {
        if self.many.is_empty() && len <= N {
            if let Some(added) = self.few.get_mut(self.len..len) {
                added.fill(value);
            }
            self.len = len;
            return;
        }
        if self.many.is_empty() {
            self.many.extend_from_slice(&self.few[..self.len]);
        }
        self.many.resize(len, value);
        // An empty one is in `few` again.
        self.len = 0;
    }

    /// How many more fit without asking for memory.
    pub fn left(&self) -> usize {
        N.saturating_sub(self.len())
    }

    /// Whether one more asks for memory.
    pub fn is_full(&self) -> bool {
        self.left() == 0
    }

    /// The list.
    pub fn as_slice(&self) -> &[T] {
        self
    }
}

impl<T, const N: usize> Deref for SmallVec<T, N> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        if self.many.is_empty() { &self.few[..self.len] } else { &self.many }
    }
}

impl<T, const N: usize> DerefMut for SmallVec<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        if self.many.is_empty() { &mut self.few[..self.len] } else { &mut self.many }
    }
}

#[cfg(test)]
mod tests {
    use super::SmallVec;

    #[test]
    fn a_list_grows_past_its_place_and_shrinks() {
        let mut list = SmallVec::<u8, 3>::new();
        assert!(list.is_empty() && list.left() == 3);
        for n in 1..=5 {
            list.push(n);
            assert_eq!(list.is_full(), n >= 3);
        }
        assert_eq!(list.as_slice(), [1, 2, 3, 4, 5]);
        list[0] = 9;
        list.resize(2, 0);
        assert_eq!(list.as_slice(), [9, 2]);
        list.resize(0, 0);
        assert!(list.is_empty());
        list.push(7);
        assert_eq!(list.as_slice(), [7]);
        assert_eq!(SmallVec::<u8, 4>::from_elem(1, 4).as_slice(), [1; 4]);
    }
}
