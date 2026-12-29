//! What a program has open, by the number that it knows it by.

use std::collections::BTreeMap;

/// The open things of a kind. No number is given twice.
#[derive(Debug)]
pub(crate) struct Table<T> {
    last: i64,
    all: BTreeMap<i64, T>,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self { last: 0, all: BTreeMap::new() }
    }
}

impl<T> Table<T> {
    /// Keeps `value`, and gives its number.
    pub(crate) fn add(&mut self, value: T) -> i64 {
        self.last += 1;
        self.all.insert(self.last, value);
        self.last
    }

    pub(crate) fn get(&self, id: i64) -> Option<&T> {
        self.all.get(&id)
    }

    pub(crate) fn take(&mut self, id: i64) -> Option<T> {
        self.all.remove(&id)
    }

    /// Puts back what [`Table::take`] gave.
    pub(crate) fn put_back(&mut self, id: i64, value: T) {
        self.all.insert(id, value);
    }
}
