//! A vector that never has more than `N` elements, with the interface of `arrayvec`.

use std::ops::{Deref, DerefMut};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrayVec<T, const N: usize>(Vec<T>);

impl<T, const N: usize> ArrayVec<T, N> {
    pub fn new() -> Self {
        Self(Vec::with_capacity(N))
    }

    /// # Panics
    ///
    /// When it is full.
    #[inline]
    pub fn push(&mut self, value: T) {
        assert!(self.0.len() < N, "a vector of {N} elements is full");
        self.0.push(value);
    }

    pub fn is_full(&self) -> bool {
        self.0.len() == N
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl<T, const N: usize> Default for ArrayVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Deref for ArrayVec<T, N> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T, const N: usize> DerefMut for ArrayVec<T, N> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.0
    }
}

impl<T, const N: usize> From<[T; N]> for ArrayVec<T, N> {
    fn from(values: [T; N]) -> Self {
        Self(Vec::from(values))
    }
}

impl<T, const N: usize> Extend<T> for ArrayVec<T, N> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, values: I) {
        values.into_iter().for_each(|value| self.push(value));
    }
}

impl<T, const N: usize> FromIterator<T> for ArrayVec<T, N> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        let mut made = Self::new();
        made.extend(values);
        made
    }
}

impl<T, const N: usize> IntoIterator for ArrayVec<T, N> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a ArrayVec<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a mut ArrayVec<T, N> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::ArrayVec;

    #[test]
    fn it_takes_as_many_as_it_says() {
        let mut few: ArrayVec<u8, 2> = [1].into_iter().collect();
        assert!(!few.is_full());
        few.push(2);
        assert!(few.is_full());
        assert_eq!(few[..], [1, 2]);
    }

    #[test]
    #[should_panic(expected = "a vector of 1 elements is full")]
    fn it_takes_no_more() {
        let _ = [1, 2].into_iter().collect::<ArrayVec<u8, 1>>();
    }
}
