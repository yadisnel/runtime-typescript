//! Collections in layers. What a collection has when it is frozen stays in a layer that its clones share,
//! and each clone keeps what it adds, changes or takes out in a layer of its own. A clone of a frozen collection costs
//! nothing, and no clone sees what another one does.

use std::borrow::Borrow;
use std::hash::Hash;
use std::sync::Arc;

use crate::fast_hash::{Map, Set};

/// What a map has over the layers below it.
#[derive(Clone, Debug)]
struct Layer<K, V> {
    map: Map<K, V>,
    /// The keys of the layers below that are no longer there.
    gone: Set<K>,
}

impl<K, V> Default for Layer<K, V> {
    fn default() -> Self {
        Self { map: Map::default(), gone: Set::default() }
    }
}

/// A map in layers.
#[derive(Clone, Debug)]
pub(crate) struct LayeredMap<K, V> {
    own: Layer<K, V>,
    /// The frozen layers, the oldest first.
    shared: Vec<Arc<Layer<K, V>>>,
}

/// A set in layers.
pub(crate) type LayeredSet<K> = LayeredMap<K, ()>;

impl<K, V> Default for LayeredMap<K, V> {
    fn default() -> Self {
        Self { own: Layer::default(), shared: Vec::new() }
    }
}

impl<K: Clone + Eq + Hash, V> LayeredMap<K, V> {
    /// Moves what this map has of its own to a layer that its clones share from now on.
    pub(crate) fn freeze(&mut self) {
        if !(self.own.map.is_empty() && self.own.gone.is_empty()) {
            self.shared.push(Arc::new(std::mem::take(&mut self.own)));
        }
    }

    pub(crate) fn get<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        if let Some(value) = self.own.map.get(key) {
            return Some(value);
        }
        if self.shared.is_empty() || self.own.gone.contains(key) {
            return None;
        }
        for layer in self.shared.iter().rev() {
            if let Some(value) = layer.map.get(key) {
                return Some(value);
            }
            if layer.gone.contains(key) {
                return None;
            }
        }
        None
    }

    pub(crate) fn contains<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.get(key).is_some()
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        self.own.gone.remove(&key);
        self.own.map.insert(key, value);
    }

    /// Inserts `value` when nothing is there for `key`.
    pub(crate) fn insert_first(&mut self, key: K, value: V) {
        if !self.contains(&key) {
            self.insert(key, value);
        }
    }

    /// Takes `key` out, and says whether it was there.
    pub(crate) fn remove(&mut self, key: &K) -> bool {
        let is_below = self.shared.iter().any(|layer| layer.map.contains_key(key));
        let was_there = self.contains(key);
        self.own.map.remove(key);
        if is_below {
            self.own.gone.insert(key.clone());
        }
        was_there
    }

    /// What this map has that its clones do not.
    pub(crate) fn iter_own(&self) -> impl Iterator<Item = (&K, &V)> {
        self.own.map.iter()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        let below = (0..self.shared.len()).rev().flat_map(move |at| {
            let over = move |key: &K| {
                let newer = self.shared[at + 1..].iter().map(|layer| &**layer).chain([&self.own]);
                newer.into_iter().any(|layer| layer.map.contains_key(key) || layer.gone.contains(key))
            };
            self.shared[at].map.iter().filter(move |(key, _)| !over(key))
        });
        self.own.map.iter().chain(below)
    }
}

/// A list in layers. Its elements keep their places.
#[derive(Clone, Debug)]
pub(crate) struct LayeredVec<T> {
    own: Vec<T>,
    /// How many elements the frozen layers have.
    below: usize,
    /// The frozen layers, the oldest first, each with the place of its first element.
    shared: Vec<(usize, Arc<Vec<T>>)>,
}

impl<T> Default for LayeredVec<T> {
    fn default() -> Self {
        Self { own: Vec::new(), below: 0, shared: Vec::new() }
    }
}

impl<T: Clone> LayeredVec<T> {
    /// Moves what this list has of its own to a layer that its clones share from now on.
    pub(crate) fn freeze(&mut self) {
        if !self.own.is_empty() {
            let own = std::mem::take(&mut self.own);
            let start = self.below;
            self.below += own.len();
            self.shared.push((start, Arc::new(own)));
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.below + self.own.len()
    }

    /// Whether the element at `place` is in a frozen layer.
    pub(crate) fn is_frozen(&self, place: usize) -> bool {
        place < self.below
    }

    pub(crate) fn push(&mut self, value: T) {
        self.own.push(value);
    }

    /// The element at `place`.
    ///
    /// # Panics
    ///
    /// When the list is shorter.
    pub(crate) fn at(&self, place: usize) -> &T {
        if let Some(own) = place.checked_sub(self.below) {
            return &self.own[own];
        }
        let layer = self.shared.iter().rev().find(|(start, _)| *start <= place);
        let (start, layer) = layer.expect("the first layer starts at zero");
        &layer[place - start]
    }

    /// The element at `place`, to change it: a frozen layer is copied when another list has it too.
    ///
    /// # Panics
    ///
    /// When the list is shorter.
    pub(crate) fn at_mut(&mut self, place: usize) -> &mut T {
        if let Some(own) = place.checked_sub(self.below) {
            return &mut self.own[own];
        }
        let layer = self.shared.iter_mut().rev().find(|(start, _)| *start <= place);
        let (start, layer) = layer.expect("the first layer starts at zero");
        &mut Arc::make_mut(layer)[place - *start]
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.shared.iter().flat_map(|(_, layer)| layer.iter()).chain(&self.own)
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.shared.iter_mut().flat_map(|(_, layer)| Arc::make_mut(layer).iter_mut()).chain(&mut self.own)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(map: &LayeredMap<u32, &'static str>) -> Vec<(u32, &'static str)> {
        let mut all: Vec<_> = map.iter().map(|(key, value)| (*key, *value)).collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn a_clone_of_a_frozen_map_keeps_its_changes_for_itself() {
        let mut map = LayeredMap::default();
        for (key, value) in [(1, "one"), (2, "two"), (3, "three")] {
            map.insert(key, value);
        }
        map.freeze();
        let mut other = map.clone();
        other.insert(1, "uno");
        other.insert(4, "cuatro");
        assert!(other.remove(&2));
        assert!(!other.remove(&2));
        other.insert_first(3, "tres");
        assert_eq!(sorted(&other), [(1, "uno"), (3, "three"), (4, "cuatro")]);
        assert_eq!(sorted(&map), [(1, "one"), (2, "two"), (3, "three")]);
        assert_eq!((other.get(&2), other.get(&1), map.get(&4)), (None, Some(&"uno"), None));
    }

    #[test]
    fn a_map_frozen_several_times_reads_as_one() {
        let mut map = LayeredMap::default();
        map.insert(1, "one");
        map.insert(2, "two");
        map.freeze();
        map.remove(&1);
        map.insert(2, "dos");
        map.freeze();
        map.freeze();
        assert_eq!(sorted(&map), [(2, "dos")]);
        assert_eq!(map.get(&1), None);
        map.insert_first(1, "uno");
        assert_eq!(sorted(&map), [(1, "uno"), (2, "dos")]);
        map.remove(&2);
        assert_eq!(sorted(&map), [(1, "uno")]);
    }

    #[test]
    fn the_elements_of_a_list_keep_their_places() {
        let mut list = LayeredVec::default();
        list.push("a");
        list.push("b");
        list.freeze();
        list.push("c");
        list.freeze();
        let mut other = list.clone();
        other.push("d");
        list.push("e");
        *other.at_mut(1) = "B";
        *other.at_mut(3) = "D";
        assert_eq!(other.iter().copied().collect::<Vec<_>>(), ["a", "B", "c", "D"]);
        assert_eq!(list.iter().copied().collect::<Vec<_>>(), ["a", "b", "c", "e"]);
        assert_eq!((*other.at(0), *other.at(2), other.len()), ("a", "c", 4));
        for element in other.iter_mut() {
            *element = "x";
        }
        assert_eq!(*list.at(0), "a");
        assert_eq!(*other.at(2), "x");
    }
}
