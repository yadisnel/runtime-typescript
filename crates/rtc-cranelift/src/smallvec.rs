//! The interface of the `smallvec` crate that Cranelift uses, over [`Vec`]: the inline capacity of the array type only
//! says how many elements a list usually has. Storing them inline needs `unsafe`, which this crate forbids (D-063).

use std::borrow::Borrow;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::{Deref, DerefMut};

/// The array type that names the element and the usual length of a [`SmallVec`].
pub trait Array {
    /// The type of the elements.
    type Item;
}

impl<T, const N: usize> Array for [T; N] {
    type Item = T;
}

/// A list of `A::Item`.
pub struct SmallVec<A: Array> {
    items: Vec<A::Item>,
}

impl<A: Array> SmallVec<A> {
    /// An empty list, which allocates nothing.
    #[inline]
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// An empty list with room for `capacity` elements.
    #[inline]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            items: Vec::with_capacity(capacity),
        }
    }

    /// The elements of `items`.
    #[inline]
    pub fn from_vec(items: Vec<A::Item>) -> Self {
        Self { items }
    }

    /// The elements of a slice.
    #[inline]
    pub fn from_slice(items: &[A::Item]) -> Self
    where
        A::Item: Copy,
    {
        Self {
            items: items.to_vec(),
        }
    }

    /// The elements as a vector.
    #[inline]
    pub fn into_vec(self) -> Vec<A::Item> {
        self.items
    }

    /// The number of elements.
    #[inline]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Adds an element at the end. It is a method of this type, and not only of [`Vec`], so that its argument can read
    /// the value that holds the list.
    #[inline]
    pub fn push(&mut self, item: A::Item) {
        self.items.push(item);
    }

    /// Keeps the elements for which `keep` holds.
    #[inline]
    pub fn retain(&mut self, keep: impl FnMut(&mut A::Item) -> bool) {
        self.items.retain_mut(keep);
    }

    /// `count` copies of `item`.
    #[inline]
    pub fn from_elem(item: A::Item, count: usize) -> Self
    where
        A::Item: Clone,
    {
        Self {
            items: vec![item; count],
        }
    }
}

impl<A: Array> Deref for SmallVec<A> {
    type Target = Vec<A::Item>;

    #[inline]
    fn deref(&self) -> &Vec<A::Item> {
        &self.items
    }
}

impl<A: Array> DerefMut for SmallVec<A> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Vec<A::Item> {
        &mut self.items
    }
}

impl<A: Array> AsRef<[A::Item]> for SmallVec<A> {
    fn as_ref(&self) -> &[A::Item] {
        &self.items
    }
}

impl<A: Array> Borrow<[A::Item]> for SmallVec<A> {
    fn borrow(&self) -> &[A::Item] {
        &self.items
    }
}

impl<A: Array> Default for SmallVec<A> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Array<Item: Clone>> Clone for SmallVec<A> {
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
        }
    }
}

impl<A: Array<Item: fmt::Debug>> fmt::Debug for SmallVec<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.items.fmt(f)
    }
}

impl<A: Array<Item: PartialEq>> PartialEq for SmallVec<A> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<A: Array<Item: Eq>> Eq for SmallVec<A> {}

impl<A: Array<Item: Hash>> Hash for SmallVec<A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.items.hash(state);
    }
}

impl<A: Array> Extend<A::Item> for SmallVec<A> {
    #[inline]
    fn extend<I: IntoIterator<Item = A::Item>>(&mut self, items: I) {
        self.items.extend(items);
    }
}

impl<A: Array> FromIterator<A::Item> for SmallVec<A> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = A::Item>>(items: I) -> Self {
        Self {
            items: items.into_iter().collect(),
        }
    }
}

impl<A: Array> From<Vec<A::Item>> for SmallVec<A> {
    fn from(items: Vec<A::Item>) -> Self {
        Self { items }
    }
}

impl<A: Array<Item: Clone>> From<&[A::Item]> for SmallVec<A> {
    fn from(items: &[A::Item]) -> Self {
        Self {
            items: items.to_vec(),
        }
    }
}

impl<T, const N: usize> From<[T; N]> for SmallVec<[T; N]> {
    fn from(items: [T; N]) -> Self {
        Self {
            items: Vec::from(items),
        }
    }
}

impl<A: Array> IntoIterator for SmallVec<A> {
    type Item = A::Item;
    type IntoIter = std::vec::IntoIter<A::Item>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a, A: Array> IntoIterator for &'a SmallVec<A> {
    type Item = &'a A::Item;
    type IntoIter = std::slice::Iter<'a, A::Item>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a, A: Array> IntoIterator for &'a mut SmallVec<A> {
    type Item = &'a mut A::Item;
    type IntoIter = std::slice::IterMut<'a, A::Item>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter_mut()
    }
}

/// A [`SmallVec`] of the given elements, with the forms of `vec!`.
macro_rules! smallvec {
    ($($items:tt)*) => {
        $crate::smallvec::SmallVec::from_vec(vec![$($items)*])
    };
}
pub(crate) use smallvec;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_past_the_length_of_its_array() {
        let mut list: SmallVec<[u32; 2]> = smallvec![1, 2];
        list.extend([3, 4]);
        list.push(5);
        assert_eq!(list.as_slice(), [1, 2, 3, 4, 5]);
        assert_eq!(list.iter().sum::<u32>(), 15);
        assert_eq!(
            list.clone(),
            SmallVec::<[u32; 2]>::from_slice(&[1, 2, 3, 4, 5])
        );
        assert_eq!(format!("{list:?}"), "[1, 2, 3, 4, 5]");
        assert_eq!(
            list.into_iter()
                .rev()
                .collect::<SmallVec<[u32; 8]>>()
                .as_slice(),
            [5, 4, 3, 2, 1]
        );
    }

    #[test]
    fn repeated_elements() {
        let list: SmallVec<[u8; 4]> = smallvec![7; 3];
        assert_eq!(list, SmallVec::from_elem(7, 3));
        assert!(SmallVec::<[u8; 4]>::new().is_empty());
    }
}
