//! A map and a set that number their keys in the order in which they arrive, with what this crate uses of `indexmap`.

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Index;

/// Keys with a value each.
#[derive(Debug, Clone)]
pub(crate) struct IndexMap<K, V> {
    entries: Vec<(K, V)>,
    indices: HashMap<K, usize>,
}

impl<K, V> Default for IndexMap<K, V> {
    fn default() -> Self {
        IndexMap {
            entries: Vec::new(),
            indices: HashMap::new(),
        }
    }
}

impl<K: Clone + Eq + Hash, V> IndexMap<K, V> {
    /// Gives `key` a value, and returns its index and the value it had.
    pub(crate) fn insert_full(&mut self, key: K, value: V) -> (usize, Option<V>) {
        if let Some(&index) = self.indices.get(&key) {
            return (
                index,
                Some(std::mem::replace(&mut self.entries[index].1, value)),
            );
        }
        let index = self.entries.len();
        self.indices.insert(key.clone(), index);
        self.entries.push((key, value));
        (index, None)
    }

    /// The index of `key`, which takes the default value when it is new.
    pub(crate) fn index_or_default(&mut self, key: K) -> usize
    where
        V: Default,
    {
        match self.indices.get(&key) {
            Some(&index) => index,
            None => self.insert_full(key, V::default()).0,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn get_index(&self, index: usize) -> Option<(&K, &V)> {
        self.entries.get(index).map(|(key, value)| (key, value))
    }

    pub(crate) fn get_index_mut(&mut self, index: usize) -> Option<(&K, &mut V)> {
        self.entries
            .get_mut(index)
            .map(|(key, value)| (&*key, value))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(key, value)| (key, value))
    }
}

/// Keys without a value.
#[derive(Debug, Clone)]
pub(crate) struct IndexSet<T>(IndexMap<T, ()>);

impl<T> Default for IndexSet<T> {
    fn default() -> Self {
        IndexSet(IndexMap::default())
    }
}

impl<T: Clone + Eq + Hash> IndexSet<T> {
    /// Adds `value`, and returns its index and whether it is new.
    pub(crate) fn insert_full(&mut self, value: T) -> (usize, bool) {
        let (index, before) = self.0.insert_full(value, ());
        (index, before.is_none())
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn get_index(&self, index: usize) -> Option<&T> {
        self.0.get_index(index).map(|(value, ())| value)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.0.iter().map(|(value, ())| value)
    }
}

impl<T: Clone + Eq + Hash> Index<usize> for IndexSet<T> {
    type Output = T;

    fn index(&self, index: usize) -> &T {
        &self.0.entries[index].0
    }
}

#[cfg(test)]
mod tests {
    use super::{IndexMap, IndexSet};

    #[test]
    fn a_key_keeps_its_first_index() {
        let mut map = IndexMap::default();
        assert_eq!(map.insert_full("a", 1), (0, None));
        assert_eq!(map.insert_full("b", 2), (1, None));
        assert_eq!(map.insert_full("a", 3), (0, Some(1)));
        assert_eq!(
            (map.index_or_default("b"), map.index_or_default("c")),
            (1, 2)
        );
        *map.get_index_mut(1).expect("the entry").1 = 5;
        assert_eq!(
            map.iter().collect::<Vec<_>>(),
            [(&"a", &3), (&"b", &5), (&"c", &0)]
        );
        assert_eq!((map.len(), map.get_index(3)), (3, None));

        let mut set = IndexSet::default();
        assert!(set.is_empty());
        assert_eq!(
            [set.insert_full(7), set.insert_full(8), set.insert_full(7)],
            [(0, true), (1, true), (0, false)]
        );
        assert_eq!(
            (set[1], set.get_index(0), set.iter().count()),
            (8, Some(&7), 2)
        );
    }
}
